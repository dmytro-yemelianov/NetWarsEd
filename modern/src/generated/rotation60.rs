// GENERATED from the original typed flightPitch/flightYaw Lean IR; do not edit.
#![allow(
    unused_parens,
    clippy::double_parens,
    clippy::unnecessary_cast,
    clippy::collapsible_else_if,
    clippy::nonminimal_bool
)]
use netwars_spatial::{Basis, Flight, Missile, Vec3, SINE};
pub fn rotate_basis(basis: Basis, pitch: i16, yaw: i16) -> Basis {
    let mut next = Flight {
        basis,
        pitch_rate: pitch,
        yaw_rate: yaw,
        ..Flight::default()
    };
    let mut tmp = [0i64; 6];
    if ((next.pitch_rate as i128) == (0i128)) {
    } else {
        next.basis.forward.x = ((((next.basis.forward.x as i128)
            * (SINE[(((next.pitch_rate as i128) + (512i128)) & 2047) as usize] as i128))
            + ((next.basis.up.x as i128)
                * (SINE[((next.pitch_rate as i128) & 2047) as usize] as i128)))
            >> 14) as i16;
        next.basis.forward.y = ((((next.basis.forward.y as i128)
            * (SINE[(((next.pitch_rate as i128) + (512i128)) & 2047) as usize] as i128))
            + ((next.basis.up.y as i128)
                * (SINE[((next.pitch_rate as i128) & 2047) as usize] as i128)))
            >> 14) as i16;
        next.basis.forward.z = ((((next.basis.forward.z as i128)
            * (SINE[(((next.pitch_rate as i128) + (512i128)) & 2047) as usize] as i128))
            + ((next.basis.up.z as i128)
                * (SINE[((next.pitch_rate as i128) & 2047) as usize] as i128)))
            >> 14) as i16;
        tmp[0] = ((((((next.basis.forward.x as i128) * (next.basis.forward.x as i128))
            + ((next.basis.forward.y as i128) * (next.basis.forward.y as i128)))
            + ((next.basis.forward.z as i128) * (next.basis.forward.z as i128)))
            >> 15)
            - (8192i128)) as i64;
        next.basis.forward.x = (if ((next.basis.forward.x as i128) == (0i128)) {
            (0i128)
        } else {
            (if ((next.basis.forward.x as i128) < (0i128)) {
                ((next.basis.forward.x as i128) + (tmp[0] as i128))
            } else {
                ((next.basis.forward.x as i128) - (tmp[0] as i128))
            })
        }) as i16;
        next.basis.forward.y = (if ((next.basis.forward.y as i128) == (0i128)) {
            (0i128)
        } else {
            (if ((next.basis.forward.y as i128) < (0i128)) {
                ((next.basis.forward.y as i128) + (tmp[0] as i128))
            } else {
                ((next.basis.forward.y as i128) - (tmp[0] as i128))
            })
        }) as i16;
        next.basis.forward.z = (if ((next.basis.forward.z as i128) == (0i128)) {
            (0i128)
        } else {
            (if ((next.basis.forward.z as i128) < (0i128)) {
                ((next.basis.forward.z as i128) + (tmp[0] as i128))
            } else {
                ((next.basis.forward.z as i128) - (tmp[0] as i128))
            })
        }) as i16;
        next.basis.up.x = (((((((next.basis.forward.y as i128) * (next.basis.right.z as i128))
            >> 16)
            - (((next.basis.right.y as i128) * (next.basis.forward.z as i128)) >> 16))
            * (4i128))
            + (((((next.basis.forward.y as i128) * (next.basis.right.z as i128))
                - ((next.basis.right.y as i128) * (next.basis.forward.z as i128)))
                & 65535i128)
                >> 14)) as i16 as i128) as i16;
        next.basis.up.y = (((((((next.basis.forward.z as i128) * (next.basis.right.x as i128))
            >> 16)
            - (((next.basis.right.z as i128) * (next.basis.forward.x as i128)) >> 16))
            * (4i128))
            + (((((next.basis.forward.z as i128) * (next.basis.right.x as i128))
                - ((next.basis.right.z as i128) * (next.basis.forward.x as i128)))
                & 65535i128)
                >> 14)) as i16 as i128) as i16;
        next.basis.up.z = (((((((next.basis.forward.x as i128) * (next.basis.right.y as i128))
            >> 16)
            - (((next.basis.right.x as i128) * (next.basis.forward.y as i128)) >> 16))
            * (4i128))
            + (((((next.basis.forward.x as i128) * (next.basis.right.y as i128))
                - ((next.basis.right.x as i128) * (next.basis.forward.y as i128)))
                & 65535i128)
                >> 14)) as i16 as i128) as i16;
    }
    if ((next.yaw_rate as i128) == (0i128)) {
    } else {
        next.basis.forward.x = ((((next.basis.forward.x as i128)
            * (SINE[(((next.yaw_rate as i128) + (512i128)) & 2047) as usize] as i128))
            + ((next.basis.right.x as i128)
                * (SINE[((next.yaw_rate as i128) & 2047) as usize] as i128)))
            >> 14) as i16;
        next.basis.forward.y = ((((next.basis.forward.y as i128)
            * (SINE[(((next.yaw_rate as i128) + (512i128)) & 2047) as usize] as i128))
            + ((next.basis.right.y as i128)
                * (SINE[((next.yaw_rate as i128) & 2047) as usize] as i128)))
            >> 14) as i16;
        next.basis.forward.z = ((((next.basis.forward.z as i128)
            * (SINE[(((next.yaw_rate as i128) + (512i128)) & 2047) as usize] as i128))
            + ((next.basis.right.z as i128)
                * (SINE[((next.yaw_rate as i128) & 2047) as usize] as i128)))
            >> 14) as i16;
        tmp[0] = ((((((next.basis.forward.x as i128) * (next.basis.forward.x as i128))
            + ((next.basis.forward.y as i128) * (next.basis.forward.y as i128)))
            + ((next.basis.forward.z as i128) * (next.basis.forward.z as i128)))
            >> 15)
            - (8192i128)) as i64;
        next.basis.forward.x = (if ((next.basis.forward.x as i128) == (0i128)) {
            (0i128)
        } else {
            (if ((next.basis.forward.x as i128) < (0i128)) {
                ((next.basis.forward.x as i128) + (tmp[0] as i128))
            } else {
                ((next.basis.forward.x as i128) - (tmp[0] as i128))
            })
        }) as i16;
        next.basis.forward.y = (if ((next.basis.forward.y as i128) == (0i128)) {
            (0i128)
        } else {
            (if ((next.basis.forward.y as i128) < (0i128)) {
                ((next.basis.forward.y as i128) + (tmp[0] as i128))
            } else {
                ((next.basis.forward.y as i128) - (tmp[0] as i128))
            })
        }) as i16;
        next.basis.forward.z = (if ((next.basis.forward.z as i128) == (0i128)) {
            (0i128)
        } else {
            (if ((next.basis.forward.z as i128) < (0i128)) {
                ((next.basis.forward.z as i128) + (tmp[0] as i128))
            } else {
                ((next.basis.forward.z as i128) - (tmp[0] as i128))
            })
        }) as i16;
        next.basis.right.x = (((((((next.basis.up.y as i128) * (next.basis.forward.z as i128))
            >> 16)
            - (((next.basis.forward.y as i128) * (next.basis.up.z as i128)) >> 16))
            * (4i128))
            + (((((next.basis.up.y as i128) * (next.basis.forward.z as i128))
                - ((next.basis.forward.y as i128) * (next.basis.up.z as i128)))
                & 65535i128)
                >> 14)) as i16 as i128) as i16;
        next.basis.right.y = (((((((next.basis.up.z as i128) * (next.basis.forward.x as i128))
            >> 16)
            - (((next.basis.forward.z as i128) * (next.basis.up.x as i128)) >> 16))
            * (4i128))
            + (((((next.basis.up.z as i128) * (next.basis.forward.x as i128))
                - ((next.basis.forward.z as i128) * (next.basis.up.x as i128)))
                & 65535i128)
                >> 14)) as i16 as i128) as i16;
        next.basis.right.z = (((((((next.basis.up.x as i128) * (next.basis.forward.y as i128))
            >> 16)
            - (((next.basis.forward.x as i128) * (next.basis.up.y as i128)) >> 16))
            * (4i128))
            + (((((next.basis.up.x as i128) * (next.basis.forward.y as i128))
                - ((next.basis.forward.x as i128) * (next.basis.up.y as i128)))
                & 65535i128)
                >> 14)) as i16 as i128) as i16;
    }
    next.basis
}

pub fn rotate_basis_3axis(basis: Basis, pitch: i16, roll: i16, yaw: i16) -> Basis {
    let mut next = Missile {
        basis,
        pitch_rate: pitch,
        roll_rate: roll,
        yaw_rate: yaw,
        ..Missile::default()
    };
    let mut tmp = [0i64; 6];
    if ((next.pitch_rate as i128) == (0i128)) {
    } else {
        next.basis.forward.x = ((((next.basis.forward.x as i128)
            * (SINE[(((next.pitch_rate as i128) + (512i128)) & 2047) as usize] as i128))
            + ((next.basis.up.x as i128)
                * (SINE[((next.pitch_rate as i128) & 2047) as usize] as i128)))
            >> 14) as i16;
        next.basis.forward.y = ((((next.basis.forward.y as i128)
            * (SINE[(((next.pitch_rate as i128) + (512i128)) & 2047) as usize] as i128))
            + ((next.basis.up.y as i128)
                * (SINE[((next.pitch_rate as i128) & 2047) as usize] as i128)))
            >> 14) as i16;
        next.basis.forward.z = ((((next.basis.forward.z as i128)
            * (SINE[(((next.pitch_rate as i128) + (512i128)) & 2047) as usize] as i128))
            + ((next.basis.up.z as i128)
                * (SINE[((next.pitch_rate as i128) & 2047) as usize] as i128)))
            >> 14) as i16;
        tmp[0] = ((((((next.basis.forward.x as i128) * (next.basis.forward.x as i128))
            + ((next.basis.forward.y as i128) * (next.basis.forward.y as i128)))
            + ((next.basis.forward.z as i128) * (next.basis.forward.z as i128)))
            >> 15)
            - (8192i128)) as i64;
        next.basis.forward.x = (if ((next.basis.forward.x as i128) == (0i128)) {
            (0i128)
        } else {
            (if ((next.basis.forward.x as i128) < (0i128)) {
                ((next.basis.forward.x as i128) + (tmp[0] as i128))
            } else {
                ((next.basis.forward.x as i128) - (tmp[0] as i128))
            })
        }) as i16;
        next.basis.forward.y = (if ((next.basis.forward.y as i128) == (0i128)) {
            (0i128)
        } else {
            (if ((next.basis.forward.y as i128) < (0i128)) {
                ((next.basis.forward.y as i128) + (tmp[0] as i128))
            } else {
                ((next.basis.forward.y as i128) - (tmp[0] as i128))
            })
        }) as i16;
        next.basis.forward.z = (if ((next.basis.forward.z as i128) == (0i128)) {
            (0i128)
        } else {
            (if ((next.basis.forward.z as i128) < (0i128)) {
                ((next.basis.forward.z as i128) + (tmp[0] as i128))
            } else {
                ((next.basis.forward.z as i128) - (tmp[0] as i128))
            })
        }) as i16;
        next.basis.up.x = (((((((next.basis.forward.y as i128) * (next.basis.right.z as i128))
            >> 16)
            - (((next.basis.right.y as i128) * (next.basis.forward.z as i128)) >> 16))
            * (4i128))
            + (((((next.basis.forward.y as i128) * (next.basis.right.z as i128))
                - ((next.basis.right.y as i128) * (next.basis.forward.z as i128)))
                & 65535i128)
                >> 14)) as i16 as i128) as i16;
        next.basis.up.y = (((((((next.basis.forward.z as i128) * (next.basis.right.x as i128))
            >> 16)
            - (((next.basis.right.z as i128) * (next.basis.forward.x as i128)) >> 16))
            * (4i128))
            + (((((next.basis.forward.z as i128) * (next.basis.right.x as i128))
                - ((next.basis.right.z as i128) * (next.basis.forward.x as i128)))
                & 65535i128)
                >> 14)) as i16 as i128) as i16;
        next.basis.up.z = (((((((next.basis.forward.x as i128) * (next.basis.right.y as i128))
            >> 16)
            - (((next.basis.right.x as i128) * (next.basis.forward.y as i128)) >> 16))
            * (4i128))
            + (((((next.basis.forward.x as i128) * (next.basis.right.y as i128))
                - ((next.basis.right.x as i128) * (next.basis.forward.y as i128)))
                & 65535i128)
                >> 14)) as i16 as i128) as i16;
    }
    if ((next.roll_rate as i128) == (0i128)) {
    } else {
        next.basis.right.x = ((((next.basis.right.x as i128)
            * (SINE[(((next.roll_rate as i128) + (512i128)) & 2047) as usize] as i128))
            + ((next.basis.up.x as i128)
                * (SINE[((next.roll_rate as i128) & 2047) as usize] as i128)))
            >> 14) as i16;
        next.basis.right.y = ((((next.basis.right.y as i128)
            * (SINE[(((next.roll_rate as i128) + (512i128)) & 2047) as usize] as i128))
            + ((next.basis.up.y as i128)
                * (SINE[((next.roll_rate as i128) & 2047) as usize] as i128)))
            >> 14) as i16;
        next.basis.right.z = ((((next.basis.right.z as i128)
            * (SINE[(((next.roll_rate as i128) + (512i128)) & 2047) as usize] as i128))
            + ((next.basis.up.z as i128)
                * (SINE[((next.roll_rate as i128) & 2047) as usize] as i128)))
            >> 14) as i16;
        tmp[0] = ((((((next.basis.right.x as i128) * (next.basis.right.x as i128))
            + ((next.basis.right.y as i128) * (next.basis.right.y as i128)))
            + ((next.basis.right.z as i128) * (next.basis.right.z as i128)))
            >> 15)
            - (8192i128)) as i64;
        next.basis.right.x = (if ((next.basis.right.x as i128) == (0i128)) {
            (0i128)
        } else {
            (if ((next.basis.right.x as i128) < (0i128)) {
                ((next.basis.right.x as i128) + (tmp[0] as i128))
            } else {
                ((next.basis.right.x as i128) - (tmp[0] as i128))
            })
        }) as i16;
        next.basis.right.y = (if ((next.basis.right.y as i128) == (0i128)) {
            (0i128)
        } else {
            (if ((next.basis.right.y as i128) < (0i128)) {
                ((next.basis.right.y as i128) + (tmp[0] as i128))
            } else {
                ((next.basis.right.y as i128) - (tmp[0] as i128))
            })
        }) as i16;
        next.basis.right.z = (if ((next.basis.right.z as i128) == (0i128)) {
            (0i128)
        } else {
            (if ((next.basis.right.z as i128) < (0i128)) {
                ((next.basis.right.z as i128) + (tmp[0] as i128))
            } else {
                ((next.basis.right.z as i128) - (tmp[0] as i128))
            })
        }) as i16;
        next.basis.up.x = (((((((next.basis.forward.y as i128) * (next.basis.right.z as i128))
            >> 16)
            - (((next.basis.right.y as i128) * (next.basis.forward.z as i128)) >> 16))
            * (4i128))
            + (((((next.basis.forward.y as i128) * (next.basis.right.z as i128))
                - ((next.basis.right.y as i128) * (next.basis.forward.z as i128)))
                & 65535i128)
                >> 14)) as i16 as i128) as i16;
        next.basis.up.y = (((((((next.basis.forward.z as i128) * (next.basis.right.x as i128))
            >> 16)
            - (((next.basis.right.z as i128) * (next.basis.forward.x as i128)) >> 16))
            * (4i128))
            + (((((next.basis.forward.z as i128) * (next.basis.right.x as i128))
                - ((next.basis.right.z as i128) * (next.basis.forward.x as i128)))
                & 65535i128)
                >> 14)) as i16 as i128) as i16;
        next.basis.up.z = (((((((next.basis.forward.x as i128) * (next.basis.right.y as i128))
            >> 16)
            - (((next.basis.right.x as i128) * (next.basis.forward.y as i128)) >> 16))
            * (4i128))
            + (((((next.basis.forward.x as i128) * (next.basis.right.y as i128))
                - ((next.basis.right.x as i128) * (next.basis.forward.y as i128)))
                & 65535i128)
                >> 14)) as i16 as i128) as i16;
    }
    if ((next.yaw_rate as i128) == (0i128)) {
    } else {
        next.basis.forward.x = ((((next.basis.forward.x as i128)
            * (SINE[(((next.yaw_rate as i128) + (512i128)) & 2047) as usize] as i128))
            + ((next.basis.right.x as i128)
                * (SINE[((next.yaw_rate as i128) & 2047) as usize] as i128)))
            >> 14) as i16;
        next.basis.forward.y = ((((next.basis.forward.y as i128)
            * (SINE[(((next.yaw_rate as i128) + (512i128)) & 2047) as usize] as i128))
            + ((next.basis.right.y as i128)
                * (SINE[((next.yaw_rate as i128) & 2047) as usize] as i128)))
            >> 14) as i16;
        next.basis.forward.z = ((((next.basis.forward.z as i128)
            * (SINE[(((next.yaw_rate as i128) + (512i128)) & 2047) as usize] as i128))
            + ((next.basis.right.z as i128)
                * (SINE[((next.yaw_rate as i128) & 2047) as usize] as i128)))
            >> 14) as i16;
        tmp[0] = ((((((next.basis.forward.x as i128) * (next.basis.forward.x as i128))
            + ((next.basis.forward.y as i128) * (next.basis.forward.y as i128)))
            + ((next.basis.forward.z as i128) * (next.basis.forward.z as i128)))
            >> 15)
            - (8192i128)) as i64;
        next.basis.forward.x = (if ((next.basis.forward.x as i128) == (0i128)) {
            (0i128)
        } else {
            (if ((next.basis.forward.x as i128) < (0i128)) {
                ((next.basis.forward.x as i128) + (tmp[0] as i128))
            } else {
                ((next.basis.forward.x as i128) - (tmp[0] as i128))
            })
        }) as i16;
        next.basis.forward.y = (if ((next.basis.forward.y as i128) == (0i128)) {
            (0i128)
        } else {
            (if ((next.basis.forward.y as i128) < (0i128)) {
                ((next.basis.forward.y as i128) + (tmp[0] as i128))
            } else {
                ((next.basis.forward.y as i128) - (tmp[0] as i128))
            })
        }) as i16;
        next.basis.forward.z = (if ((next.basis.forward.z as i128) == (0i128)) {
            (0i128)
        } else {
            (if ((next.basis.forward.z as i128) < (0i128)) {
                ((next.basis.forward.z as i128) + (tmp[0] as i128))
            } else {
                ((next.basis.forward.z as i128) - (tmp[0] as i128))
            })
        }) as i16;
        next.basis.right.x = (((((((next.basis.up.y as i128) * (next.basis.forward.z as i128))
            >> 16)
            - (((next.basis.forward.y as i128) * (next.basis.up.z as i128)) >> 16))
            * (4i128))
            + (((((next.basis.up.y as i128) * (next.basis.forward.z as i128))
                - ((next.basis.forward.y as i128) * (next.basis.up.z as i128)))
                & 65535i128)
                >> 14)) as i16 as i128) as i16;
        next.basis.right.y = (((((((next.basis.up.z as i128) * (next.basis.forward.x as i128))
            >> 16)
            - (((next.basis.forward.z as i128) * (next.basis.up.x as i128)) >> 16))
            * (4i128))
            + (((((next.basis.up.z as i128) * (next.basis.forward.x as i128))
                - ((next.basis.forward.z as i128) * (next.basis.up.x as i128)))
                & 65535i128)
                >> 14)) as i16 as i128) as i16;
        next.basis.right.z = (((((((next.basis.up.x as i128) * (next.basis.forward.y as i128))
            >> 16)
            - (((next.basis.forward.x as i128) * (next.basis.up.y as i128)) >> 16))
            * (4i128))
            + (((((next.basis.up.x as i128) * (next.basis.forward.y as i128))
                - ((next.basis.forward.x as i128) * (next.basis.up.y as i128)))
                & 65535i128)
                >> 14)) as i16 as i128) as i16;
    }
    next.basis
}

pub fn visual_range(position: Vec3, observer_pos: Vec3, model_exponent: i16) -> i16 {
    let mut next = Missile {
        pos: position,
        ..Missile::default()
    };
    let mut relative = Vec3::default();
    let mut normal_shift: i16;
    relative.x = ((next.pos.x as i128) - (observer_pos.x as i128)) as i64;
    relative.y = ((next.pos.y as i128) - (observer_pos.y as i128)) as i64;
    relative.z = ((next.pos.z as i128) - (observer_pos.z as i128)) as i64;
    normal_shift = (model_exponent as i128) as i16;
    for _ in 0..64 {
        if (((((((relative.x as i128) >> 16) as i32 as i128) < (-16385i128))
            || ((((relative.x as i128) >> 16) as i32 as i128) >= (16385i128)))
            || (((((relative.y as i128) >> 16) as i32 as i128) < (-16385i128))
                || ((((relative.y as i128) >> 16) as i32 as i128) >= (16385i128))))
            || (((((relative.z as i128) >> 16) as i32 as i128) < (-16385i128))
                || ((((relative.z as i128) >> 16) as i32 as i128) >= (16385i128))))
        {
            relative.x = ((relative.x as i128) >> 1) as i64;
            relative.y = ((relative.y as i128) >> 1) as i64;
            relative.z = ((relative.z as i128) >> 1) as i64;
            normal_shift = ((normal_shift as i128) - (1i128)) as i16;
        }
    }
    for _ in 0..72 {
        if (((normal_shift as i128) != (8i128))
            && !(((((((relative.x as i128) >> 16) as i32 as i128) < (-8192i128))
                || ((((relative.x as i128) >> 16) as i32 as i128) >= (8192i128)))
                || (((((relative.y as i128) >> 16) as i32 as i128) < (-8192i128))
                    || ((((relative.y as i128) >> 16) as i32 as i128) >= (8192i128))))
                || (((((relative.z as i128) >> 16) as i32 as i128) < (-8192i128))
                    || ((((relative.z as i128) >> 16) as i32 as i128) >= (8192i128)))))
        {
            relative.x = ((relative.x as i128) * (2i128)) as i64;
            relative.y = ((relative.y as i128) * (2i128)) as i64;
            relative.z = ((relative.z as i128) * (2i128)) as i64;
            normal_shift = ((normal_shift as i128) + (1i128)) as i16;
        }
    }
    next.visual_scale = (normal_shift as i128) as i16;
    next.visual_scale
}
