//! An equirectangular panorama of linear radiance: what a `.hdr` sky file
//! decodes to, on the CPU, before the GPU is given it.

use glam::Vec3;

use crate::render3d::lighting::SkyGradient;

/// Why a panorama could not be made.
#[derive(Debug, Clone, PartialEq)]
pub enum PanoramaError {
    /// The file is larger than a panorama may be
    /// ([`Panorama::MAX_WIDTH`] × [`Panorama::MAX_HEIGHT`]): refused before
    /// its pixels are decoded.
    TooLarge {
        /// Its width, in texels.
        width: u32,
        /// Its height, in texels.
        height: u32,
    },
    /// It has no texels, or fewer than its size says.
    Empty,
    /// It is not a Radiance `.hdr` file the decoder can read.
    Decode(String),
}

impl std::fmt::Display for PanoramaError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLarge { width, height } => write!(
                f,
                "a {width} × {height} panorama is larger than the {} × {} a sky may be (its \
                 pixels alone would take {} MB to decode); make it smaller",
                Panorama::MAX_WIDTH,
                Panorama::MAX_HEIGHT,
                (u64::from(*width) * u64::from(*height) * 12) >> 20
            ),
            Self::Empty => write!(f, "a panorama has no texels"),
            Self::Decode(why) => write!(f, "not a Radiance .hdr panorama: {why}"),
        }
    }
}

impl std::error::Error for PanoramaError {}

/// A sky in every direction as one image: longitude across, latitude
/// down — the equirectangular projection `.hdr` skies are made in.
///
/// **Linear radiance**, in the light units' energy — a luminance over K,
/// as a gradient sky's colours are (ARCHITECTURE "Light units"); no sRGB
/// anywhere. Its centre looks down −Z, the world's forward, and +X is to
/// its right; the top row is straight up ([`direction`](Self::direction)).
/// Every texel is finite and within `0..=`[`MAX_RADIANCE`](Self::MAX_RADIANCE),
/// what a half float holds: made so by [`new`](Self::new).
#[derive(Debug, Clone, PartialEq)]
pub struct Panorama {
    width: u32,
    height: u32,
    texels: Vec<[f32; 3]>,
}

impl Panorama {
    /// The widest file accepted: 8192, four times WebGL2's texture limit.
    pub const MAX_WIDTH: u32 = 8192;
    /// The tallest file accepted: 4096, an 8192-wide panorama's height.
    pub const MAX_HEIGHT: u32 = 4096;
    /// The brightest a texel may be: an `Rgba16Float` texel's largest
    /// finite value. A sun past it is clamped, losing what is above.
    pub const MAX_RADIANCE: f32 = 65504.0;

    /// A panorama of `width` × `height` texels, row by row from the top.
    /// A texel that is negative or not a number reads 0, one past
    /// [`MAX_RADIANCE`](Self::MAX_RADIANCE) reads that.
    pub fn new(width: u32, height: u32, mut texels: Vec<[f32; 3]>) -> Result<Self, PanoramaError> {
        let count = u64::from(width) * u64::from(height);
        if count == 0 || (texels.len() as u64) < count {
            return Err(PanoramaError::Empty);
        }
        texels.truncate(count as usize);
        for texel in &mut texels {
            for c in texel.iter_mut() {
                *c = if c.is_nan() {
                    0.0
                } else {
                    c.clamp(0.0, Self::MAX_RADIANCE)
                };
            }
        }
        Ok(Self {
            width,
            height,
            texels,
        })
    }

    /// One colour every way, `width` × `height` texels.
    pub fn uniform(color: [f32; 3], width: u32, height: u32) -> Result<Self, PanoramaError> {
        Self::new(width, height, vec![color; (width * height) as usize])
    }

    /// `sky` drawn into a `width` × `height` panorama, each texel the
    /// gradient along its centre's direction: a gradient sky lit by as a
    /// panorama is.
    pub fn from_gradient(sky: &SkyGradient, width: u32, height: u32) -> Self {
        let (width, height) = (width.max(1), height.max(1));
        let sky = sky.sanitized();
        let texels = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .map(|(x, y)| {
                let u = (x as f32 + 0.5) / width as f32;
                let v = (y as f32 + 0.5) / height as f32;
                sky.color(Self::direction(u, v)).to_array()
            })
            .collect();
        Self::new(width, height, texels).expect("width × height texels, each finite")
    }

    /// Decodes a Radiance `.hdr` file's `bytes`. A file over
    /// [`MAX_WIDTH`](Self::MAX_WIDTH) × [`MAX_HEIGHT`](Self::MAX_HEIGHT)
    /// is refused from its header, before its pixels are decoded.
    pub fn decode_hdr(bytes: &[u8]) -> Result<Self, PanoramaError> {
        use image::ImageDecoder;
        let decoder = image::codecs::hdr::HdrDecoder::new(std::io::Cursor::new(bytes))
            .map_err(|e| PanoramaError::Decode(e.to_string()))?;
        let (width, height) = decoder.dimensions();
        if width > Self::MAX_WIDTH || height > Self::MAX_HEIGHT {
            return Err(PanoramaError::TooLarge { width, height });
        }
        if width == 0 || height == 0 {
            return Err(PanoramaError::Empty);
        }
        let mut bytes = vec![0u8; decoder.total_bytes() as usize];
        decoder
            .read_image(&mut bytes)
            .map_err(|e| PanoramaError::Decode(e.to_string()))?;
        let texels = bytes
            .as_chunks::<12>()
            .0
            .iter()
            .map(|texel| {
                let channel = |i: usize| {
                    f32::from_ne_bytes([
                        texel[i * 4],
                        texel[i * 4 + 1],
                        texel[i * 4 + 2],
                        texel[i * 4 + 3],
                    ])
                };
                [channel(0), channel(1), channel(2)]
            })
            .collect();
        Self::new(width, height, texels)
    }

    /// Its width, in texels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Its height, in texels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Its texels, row by row from the top.
    pub fn texels(&self) -> &[[f32; 3]] {
        &self.texels
    }

    /// Half its size each way — `max(1, n / 2)`, a texture mip's — each
    /// texel the mean of the two by two it covers (an odd last row or
    /// column folded into its neighbour's).
    pub fn halved(&self) -> Self {
        let (width, height) = ((self.width / 2).max(1), (self.height / 2).max(1));
        let at = |x: u32, y: u32| {
            let (x, y) = (x.min(self.width - 1), y.min(self.height - 1));
            Vec3::from(self.texels[(y * self.width + x) as usize])
        };
        let texels = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .map(|(x, y)| {
                let (x, y) = (x * 2, y * 2);
                ((at(x, y) + at(x + 1, y) + at(x, y + 1) + at(x + 1, y + 1)) * 0.25).to_array()
            })
            .collect();
        Self {
            width,
            height,
            texels,
        }
    }

    /// Itself halved until neither side is over `limit` (at least 1): a
    /// panorama larger than the device's `max_texture_dimension_2d` —
    /// 2048 on WebGL2 — made to fit before it is uploaded.
    pub fn fit_within(self, limit: u32) -> Self {
        let limit = limit.max(1);
        let mut fitted = self;
        while fitted.width > limit || fitted.height > limit {
            fitted = fitted.halved();
        }
        fitted
    }

    /// The way the point `(u, v)` of the image looks, both in `0..=1` from
    /// the top left: its centre `(0.5, 0.5)` down −Z, `u` 0.75 toward +X,
    /// `v` 0 straight up. `equirect3d.wgsl`'s twin.
    pub fn direction(u: f32, v: f32) -> Vec3 {
        let longitude = (u - 0.5) * std::f32::consts::TAU;
        let polar = v * std::f32::consts::PI;
        let (sin_polar, cos_polar) = polar.sin_cos();
        let (sin_longitude, cos_longitude) = longitude.sin_cos();
        Vec3::new(
            sin_polar * sin_longitude,
            cos_polar,
            -sin_polar * cos_longitude,
        )
    }

    /// Where `direction` (unit length) lands on the image: the inverse of
    /// [`direction`](Self::direction), `u` in `0..1` wrapping.
    pub fn uv(direction: Vec3) -> (f32, f32) {
        let u = 0.5 + direction.x.atan2(-direction.z) / std::f32::consts::TAU;
        let v = direction.y.clamp(-1.0, 1.0).acos() / std::f32::consts::PI;
        (u.rem_euclid(1.0), v)
    }

    /// The radiance it holds along `direction` (unit length): the texel
    /// the direction lands in, unfiltered.
    pub fn radiance(&self, direction: Vec3) -> Vec3 {
        let (u, v) = Self::uv(direction);
        let x = ((u * self.width as f32) as u32).min(self.width - 1);
        let y = ((v * self.height as f32) as u32).min(self.height - 1);
        Vec3::from(self.texels[(y * self.width + x) as usize])
    }
}

#[cfg(test)]
mod tests;
