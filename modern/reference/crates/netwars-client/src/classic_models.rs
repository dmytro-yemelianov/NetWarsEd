//! Read original DOS v2.06 model geometry from a locally owned, verified image.
//! No original executable or geometry is included in the project.
use netwars_spatial::Axis3;
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    path::Path,
    sync::{Arc, OnceLock},
};

const MZ_SHA: &str = "eca3ef16f425e901534b8b0ace0e2a07631b267d859bb48ddbf436b08e7faea4";
const RAW_SHA: &str = "79f5a7663f7804b507032c2ad26cd3cce6d40b407e66926b5bba4113aa89464b";
const DATA_SEGMENT: usize = 0x11220;
const FACE_OFFSET: usize = 0x126;
const FACE_SIZE: usize = 14;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum ModelKind {
    TypeOne,
    TypeTwo,
    TypeThree,
    TypeFour,
    TypeFourAttack,
    Linked,
    PlayerMissile,
    HostileMissileOne,
    HostileMissileTwo,
    Shield,
    Ammo,
    Boost,
    Gun,
    LevelSelector,
}

// DS-relative model addresses established from original spawn, launch and pickup code.
const MODEL_OFFSETS: [usize; 14] = [
    0x5854, 0x5cfa, 0x61a0, 0x6646, 0x6aec, 0x86d0, 0x822a, 0x3c70, 0x4116, 0x6f92, 0x8b76, 0x78de,
    0x7d84, 0x45bc,
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Face {
    pub color: u8,
    pub vertices: Vec<usize>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassicModel {
    /// Original local coordinates in right, up, forward order.
    pub vertices: Vec<[i16; 3]>,
    pub faces: Vec<Face>,
}
#[derive(Clone, Debug)]
pub struct ClassicModels {
    models: Vec<ClassicModel>,
    explosion_directions: [Axis3; 38],
    speaker_tables: [Vec<u16>; 5],
    bitmap_font: [u8; 2048],
    vector_font: [Vec<(i16, i16)>; 36],
}

fn word(bytes: &[u8], offset: usize) -> Result<i16, String> {
    let raw = bytes.get(offset..offset + 2).ok_or("truncated DOS model")?;
    Ok(i16::from_le_bytes([raw[0], raw[1]]))
}

fn parse_model(module: &[u8], offset: usize) -> Result<ClassicModel, String> {
    let start = DATA_SEGMENT
        .checked_add(offset)
        .ok_or("model offset overflow")?;
    let vertices = usize::try_from(word(module, start + 2)?).map_err(|_| "invalid vertex count")?;
    let faces = usize::try_from(word(module, start + 4)?).map_err(|_| "invalid face count")?;
    if vertices == 0 || vertices > 48 || faces == 0 || faces > 64 {
        return Err("DOS model exceeds its fixed-size record".into());
    }
    let mut points = Vec::with_capacity(vertices);
    for i in 0..vertices {
        let at = start + 6 + i * 6;
        points.push([
            word(module, at)?,
            word(module, at + 2)?,
            word(module, at + 4)?,
        ]);
    }
    let mut polygons = Vec::with_capacity(faces);
    for i in 0..faces {
        let at = start + FACE_OFFSET + i * FACE_SIZE;
        let color = word(module, at)?;
        let count = word(module, at + 2)?;
        if !(0..=15).contains(&color) || !(2..=5).contains(&count) {
            return Err("invalid DOS face color or size".into());
        }
        let mut indices = Vec::with_capacity(count as usize);
        for j in 0..count as usize {
            let index = usize::try_from(word(module, at + 4 + j * 2)?)
                .map_err(|_| "negative DOS vertex index")?;
            if index >= vertices {
                return Err("DOS face references a missing vertex".into());
            }
            indices.push(index);
        }
        polygons.push(Face {
            color: color as u8,
            vertices: indices,
        });
    }
    Ok(ClassicModel {
        vertices: points,
        faces: polygons,
    })
}

impl ClassicModels {
    /// Accepts only the pinned, statically decompressed module or derived MZ.
    pub fn load(path: &Path) -> Result<Self, String> {
        let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let hash = format!("{:x}", Sha256::digest(&bytes));
        let module = if hash == RAW_SHA {
            bytes.as_slice()
        } else if hash == MZ_SHA {
            let header = usize::try_from(word(&bytes, 8)?).map_err(|_| "invalid MZ header")? * 16;
            bytes.get(header..).ok_or("truncated MZ header")?
        } else {
            return Err("file is not the verified unpacked NetWars DOS v2.06 image".into());
        };
        let models = MODEL_OFFSETS
            .iter()
            .map(|&off| parse_model(module, off))
            .collect::<Result<Vec<_>, _>>()?;
        let mut explosion_directions = [Axis3::default(); 38];
        for (i, direction) in explosion_directions.iter_mut().enumerate() {
            let at = DATA_SEGMENT + 0x2902 + i * 6;
            *direction = Axis3 {
                x: word(module, at)?,
                y: word(module, at + 2)?,
                z: word(module, at + 4)?,
            };
        }
        let mut speaker_tables: [Vec<u16>; 5] = std::array::from_fn(|_| Vec::new());
        for (table, (offset, expected)) in speaker_tables.iter_mut().zip([
            (0xa2c4, 16),
            (0xa2e6, 8),
            (0xa2f8, 4),
            (0xa302, 8),
            (0xa314, 10),
        ]) {
            let start = DATA_SEGMENT + offset;
            if word(module, start)? != expected {
                return Err("invalid DOS speaker effect length".into());
            }
            for i in 0..expected as usize {
                table.push(word(module, start + 2 + i * 2)? as u16);
            }
        }
        let mut vector_font: [Vec<(i16, i16)>; 36] = std::array::from_fn(|_| Vec::new());
        for (index, glyph) in vector_font.iter_mut().enumerate() {
            let character = if index < 10 {
                b'0' + index as u8
            } else {
                b'A' + (index - 10) as u8
            };
            let table = if character.is_ascii_digit() {
                0x30f0
            } else {
                0x30e2
            };
            let address = usize::try_from(word(
                module,
                DATA_SEGMENT + table + usize::from(character) * 2,
            )?)
            .map_err(|_| "invalid DOS vector font pointer")?;
            let mut terminated = false;
            for point in 0..64 {
                let x = word(module, DATA_SEGMENT + address + point * 4)?;
                if x == 255 {
                    terminated = true;
                    break;
                }
                let y = word(module, DATA_SEGMENT + address + point * 4 + 2)?;
                glyph.push((x, y));
            }
            if !terminated {
                return Err("unterminated DOS vector glyph".into());
            }
        }
        Ok(Self {
            models,
            explosion_directions,
            speaker_tables,
            bitmap_font: module
                .get(DATA_SEGMENT + 0x3332..DATA_SEGMENT + 0x3b32)
                .ok_or("truncated DOS bitmap font")?
                .try_into()
                .map_err(|_| "invalid DOS bitmap font")?,
            vector_font,
        })
    }

    pub fn model(&self, kind: ModelKind) -> &ClassicModel {
        &self.models[kind as usize]
    }

    /// Directions used by the original 38-fragment filled-mode explosions.
    pub fn explosion_directions(&self) -> &[Axis3; 38] {
        &self.explosion_directions
    }

    /// PIT divisor sequences from the verified local DOS image only.
    pub fn speaker_tables(&self) -> &[Vec<u16>; 5] {
        &self.speaker_tables
    }

    pub fn bitmap_font(&self) -> &[u8; 2048] {
        &self.bitmap_font
    }

    pub fn vector_glyph(&self, character: u8) -> Option<&[(i16, i16)]> {
        let index = if character.is_ascii_digit() {
            usize::from(character - b'0')
        } else if character.is_ascii_uppercase() {
            usize::from(character - b'A') + 10
        } else {
            return None;
        };
        Some(&self.vector_font[index])
    }
}

/// Resolve once so all scene resets share the same decoded models.
pub fn local_models() -> Option<Arc<ClassicModels>> {
    static MODELS: OnceLock<Option<Arc<ClassicModels>>> = OnceLock::new();
    MODELS
        .get_or_init(|| {
            if let Some(path) = env::var_os("NETWARS_CLASSIC_ASSETS") {
                return match ClassicModels::load(Path::new(&path)) {
                    Ok(models) => Some(Arc::new(models)),
                    Err(error) => {
                        eprintln!("Cannot load classic NetWars models: {error}");
                        None
                    }
                };
            }
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
            [
                "out/verification/rea-20261028/classic-v206-unpacked-analysis.exe",
                "out/unpacked-v206.bin",
                // The modern copy lives under modern/reference; keep the
                // original assets local to the enclosing repository.
                "../../out/verification/rea-20261028/classic-v206-unpacked-analysis.exe",
                "../../out/unpacked-v206.bin",
            ]
            .iter()
            .find_map(|path| ClassicModels::load(&root.join(path)).ok().map(Arc::new))
        })
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_an_unverified_file() {
        use std::io::Write;
        let mut file = tempfile::NamedTempFile::new().unwrap();
        file.write_all(b"not the pinned DOS image").unwrap();
        let result = ClassicModels::load(file.path());
        assert!(matches!(result, Err(error) if error.contains("not the verified")));
    }

    #[test]
    fn parses_fixed_records_and_rejects_bad_faces() {
        let mut module = vec![0u8; DATA_SEGMENT + 0x600];
        let start = DATA_SEGMENT + 0x10;
        let set = |buffer: &mut [u8], offset: usize, value: i16| {
            buffer[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
        };
        set(&mut module, start + 2, 3);
        set(&mut module, start + 4, 1);
        for (i, value) in [1, 2, 3, -4, 5, 6, 7, 8, 9].into_iter().enumerate() {
            set(&mut module, start + 6 + i * 2, value);
        }
        let face = start + FACE_OFFSET;
        for (i, value) in [12, 3, 0, 1, 2].into_iter().enumerate() {
            set(&mut module, face + i * 2, value);
        }
        let model = parse_model(&module, 0x10).unwrap();
        assert_eq!(model.vertices, [[1, 2, 3], [-4, 5, 6], [7, 8, 9]]);
        assert_eq!(
            model.faces,
            [Face {
                color: 12,
                vertices: vec![0, 1, 2]
            }]
        );
        set(&mut module, face + 8, 3);
        assert!(parse_model(&module, 0x10).is_err());
        assert!(parse_model(&module[..100], 0x10).is_err());
    }
}
