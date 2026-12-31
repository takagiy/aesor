use crate::util::{point, Vec3};
use crate::{Draw, Object, Reflect, Setting};
use image::imageops::{blur, overlay};
use image::{Rgba, RgbaImage};

/// The shadow a shape casts on the surface below it.
#[derive(Clone)]
pub struct DropShadow {
    pub offset: Vec3,
    /// Standard deviation of the blur in pixels.
    pub softness: f64,
    pub color: Rgba<u8>,
}

/// The light a shape gives off.
///
/// `Material` only reflects. A glow without softness is evenly lit, whatever the direction of the
/// light around it. Soft ones on top of it spill over the edge.
#[derive(Clone)]
pub struct Glow {
    /// Standard deviation of the blur in pixels.
    pub softness: f64,
    pub color: Rgba<u8>,
}

/// A drawing that keeps its drop shadows in an image of their own.
///
/// When things stand close together, all shadows can then go below all bodies, so that none falls
/// on a neighbor.
pub struct Layers {
    pub shadow: RgbaImage,
    pub body: RgbaImage,
}

impl Layers {
    pub fn new(width: u32, height: u32) -> Self {
        Layers {
            shadow: RgbaImage::new(width, height),
            body: RgbaImage::new(width, height),
        }
    }

    pub fn draw<T: Draw>(&mut self, object: &Object<T>, setting: &Setting) {
        object.draw(setting, &mut self.body);
    }

    pub fn drop_shadow<T: Reflect>(&mut self, shape: &T, shadow: &DropShadow) {
        let DropShadow {
            offset,
            softness,
            color,
        } = shadow;
        silhouette(&mut self.shadow, shape, offset, *softness, *color);
    }

    pub fn glow<T: Reflect>(&mut self, shape: &T, glow: &Glow) {
        silhouette(
            &mut self.body,
            shape,
            &point(0., 0.),
            glow.softness,
            glow.color,
        );
    }

    /// Both layers in one image, the body on top.
    pub fn merge(&self) -> RgbaImage {
        let mut img = self.shadow.clone();
        overlay(&mut img, &self.body, 0, 0);
        img
    }
}

fn silhouette<T: Reflect>(
    img: &mut RgbaImage,
    shape: &T,
    offset: &Vec3,
    softness: f64,
    color: Rgba<u8>,
) {
    let Rgba([r, g, b, opacity]) = color;
    let (w, h) = img.dimensions();
    let outline = RgbaImage::from_fn(w, h, |x, y| {
        let p = &point(x as f64, y as f64) - offset;
        let alpha = shape.normal_vec(&p).map_or(0., |(_, alpha)| alpha);
        Rgba([r, g, b, (opacity as f64 * alpha) as u8])
    });
    let soft = if softness > 0. {
        blur(&outline, softness as f32)
    } else {
        outline
    };
    overlay(img, &soft, 0, 0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::Concave;
    use crate::{IntoObject, Material};

    const WHITE: Rgba<u8> = Rgba([255, 255, 255, 255]);

    fn disc() -> Concave {
        Concave {
            center: point(20., 20.),
            radius: 8.,
            depth: 0.01,
        }
    }

    fn disc_with_shadow() -> Layers {
        let setting = Setting {
            incident: Vec3::new(0., 0., -1.),
            ambient_brightness: 1.,
            distance: 1000,
        };
        let white = Material {
            color: WHITE,
            shininess: 1,
            reflection_brightness: 0.,
        };
        let mut layers = Layers::new(40, 40);
        layers.drop_shadow(
            &disc(),
            &DropShadow {
                offset: point(0., 10.),
                softness: 0.,
                color: Rgba([0, 0, 0, 100]),
            },
        );
        layers.draw(&disc().with(white), &setting);
        layers
    }

    #[test]
    fn shadow_and_body_stay_apart() {
        let layers = disc_with_shadow();
        // Only the shadow reaches here
        assert_eq!(layers.shadow.get_pixel(20, 35)[3], 100);
        assert_eq!(layers.body.get_pixel(20, 35)[3], 0);
        // Only the body reaches here
        assert_eq!(layers.shadow.get_pixel(20, 15)[3], 0);
        assert_eq!(layers.body.get_pixel(20, 15), &WHITE);
    }

    #[test]
    fn body_covers_shadow_when_merged() {
        let img = disc_with_shadow().merge();
        assert_eq!(img.get_pixel(20, 24), &WHITE);
        assert_eq!(img.get_pixel(20, 35), &Rgba([0, 0, 0, 100]));
    }

    #[test]
    fn glow_is_even_inside_and_spills_over_the_edge() {
        let mut layers = Layers::new(40, 40);
        let hard = Glow {
            softness: 0.,
            color: WHITE,
        };
        layers.glow(&disc(), &hard);
        assert_eq!(layers.body.get_pixel(20, 14), &WHITE);
        assert_eq!(layers.body.get_pixel(20, 26), &WHITE);
        assert_eq!(layers.body.get_pixel(20, 32)[3], 0);

        let soft = Glow {
            softness: 4.,
            ..hard
        };
        layers.glow(&disc(), &soft);
        let spill = |y| layers.body.get_pixel(20, y)[3];
        assert!(spill(30) > spill(33) && spill(33) > 0);
    }
}
