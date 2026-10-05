//! Abstract 2D and 3D drawing primitives decoupled from any specific GPU API.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point2D {
    pub x: f32,
    pub y: f32,
}

impl Point2D {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point3D {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Point3D {
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self::rgba(r, g, b, 1.0)
    }

    pub const BLACK: Self = Self::rgba(0.0, 0.0, 0.0, 1.0);
    pub const WHITE: Self = Self::rgba(1.0, 1.0, 1.0, 1.0);
    pub const GREEN: Self = Self::rgba(0.1, 1.0, 0.2, 1.0);
    pub const DARK_GREEN: Self = Self::rgba(0.05, 0.35, 0.1, 1.0);
    pub const CYAN: Self = Self::rgba(0.1, 0.9, 1.0, 1.0);
    pub const RED: Self = Self::rgba(1.0, 0.2, 0.2, 1.0);
    pub const YELLOW: Self = Self::rgba(1.0, 0.9, 0.1, 1.0);
    pub const DIM_GRAY: Self = Self::rgba(0.3, 0.3, 0.3, 1.0);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line2D {
    pub start: Point2D,
    pub end: Point2D,
    pub color: Color,
    pub thickness: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DrawCommand {
    Line(Line2D),
    Circle {
        center: Point2D,
        radius: f32,
        color: Color,
        filled: bool,
    },
    Text {
        text: String,
        pos: Point2D,
        size: f32,
        color: Color,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub width: f32,
    pub height: f32,
}

impl Viewport {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width: width.max(1.0),
            height: height.max(1.0),
        }
    }

    pub fn aspect_ratio(&self) -> f32 {
        self.width / self.height
    }

    pub fn center(&self) -> Point2D {
        Point2D::new(self.width * 0.5, self.height * 0.5)
    }

    /// Converts Normalized Device Coordinates [-1.0, 1.0] to screen space [0, width], [0, height].
    /// In NDC, (-1, 1) is top-left, (1, -1) is bottom-right.
    pub fn ndc_to_screen(&self, ndc: Point2D) -> Point2D {
        let x = (ndc.x + 1.0) * 0.5 * self.width;
        let y = (1.0 - ndc.y) * 0.5 * self.height;
        Point2D::new(x, y)
    }
}

/// Headless render buffer for capturing draw commands.
#[derive(Default, Clone, Debug)]
pub struct RenderBuffer {
    pub commands: Vec<DrawCommand>,
}

impl RenderBuffer {
    pub fn new() -> Self {
        Self {
            commands: Vec::new(),
        }
    }

    pub fn clear(&mut self) {
        self.commands.clear();
    }

    pub fn add_line(&mut self, start: Point2D, end: Point2D, color: Color, thickness: f32) {
        self.commands.push(DrawCommand::Line(Line2D {
            start,
            end,
            color,
            thickness,
        }));
    }

    pub fn add_circle(&mut self, center: Point2D, radius: f32, color: Color, filled: bool) {
        self.commands.push(DrawCommand::Circle {
            center,
            radius,
            color,
            filled,
        });
    }

    pub fn add_text(&mut self, text: impl Into<String>, pos: Point2D, size: f32, color: Color) {
        self.commands.push(DrawCommand::Text {
            text: text.into(),
            pos,
            size,
            color,
        });
    }

    pub fn line_count(&self) -> usize {
        self.commands
            .iter()
            .filter(|cmd| matches!(cmd, DrawCommand::Line(_)))
            .count()
    }

    pub fn total_commands(&self) -> usize {
        self.commands.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewport_transforms_ndc_to_screen_accurately() {
        let vp = Viewport::new(800.0, 600.0);
        assert_eq!(vp.aspect_ratio(), 800.0 / 600.0);
        assert_eq!(vp.center(), Point2D::new(400.0, 300.0));

        // Center (0, 0) -> (400, 300)
        assert_eq!(vp.ndc_to_screen(Point2D::new(0.0, 0.0)), Point2D::new(400.0, 300.0));

        // Top-left (-1, 1) -> (0, 0)
        assert_eq!(vp.ndc_to_screen(Point2D::new(-1.0, 1.0)), Point2D::new(0.0, 0.0));

        // Bottom-right (1, -1) -> (800, 600)
        assert_eq!(vp.ndc_to_screen(Point2D::new(1.0, -1.0)), Point2D::new(800.0, 600.0));
    }

    #[test]
    fn render_buffer_accumulates_and_counts_primitives() {
        let mut buf = RenderBuffer::new();
        assert_eq!(buf.total_commands(), 0);

        buf.add_line(Point2D::new(0.0, 0.0), Point2D::new(10.0, 10.0), Color::GREEN, 1.0);
        buf.add_circle(Point2D::new(50.0, 50.0), 25.0, Color::RED, false);
        buf.add_text("NETWARS", Point2D::new(10.0, 20.0), 16.0, Color::CYAN);

        assert_eq!(buf.total_commands(), 3);
        assert_eq!(buf.line_count(), 1);

        buf.clear();
        assert_eq!(buf.total_commands(), 0);
    }
}
