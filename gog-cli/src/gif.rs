//! Still SVG frames → one animated GIF.
//!
//! The pixels are `raster`'s, which converts and never draws: each frame comes
//! out of `gog_core::plot::render_frames` finished, and this module only strings
//! them into a file that moves.
//!
//! Where SVG is not read as motion — a message to a friend, a slide, a post —
//! this is the file that moves.

use crate::raster;

/// Encode `frames` into an infinitely looping GIF at `path`.
///
/// `scale` multiplies the plot's own canvas: a plot is 800 by 600 unless its
/// theme says otherwise, which is small for a post, and `scale = 2` is the
/// cheapest way to a sharp one. `delays_cs` is each frame's hold in hundredths
/// of a second, which is the resolution the format has.
///
/// The file is created only once every frame is encoded, as `png::write` does:
/// a frame that cannot be drawn, such as one of more than a million shapes,
/// leaves an existing file at `path` as it was and writes no part of a GIF that
/// would claim to be the plot. Frames are named from 1 in a message, and a GIF of
/// more than a million shapes is told that its frames are counted together.
///
/// Returns the pixel size written, for the caller to report.
pub fn write(
    frames: &[String],
    path: &str,
    scale: f32,
    delays_cs: &[u16],
) -> Result<(u32, u32), String> {
    if delays_cs.len() != frames.len() {
        return Err(format!(
            "{} frames were drawn but {} holds were given",
            frames.len(),
            delays_cs.len()
        ));
    }
    let options = raster::options();

    // Started on the first frame, whose size it needs, and written to memory:
    // the file is created after the last frame, so a refused frame leaves none.
    let mut encoder: Option<gif::Encoder<Vec<u8>>> = None;
    let mut size = (0, 0);

    for (i, svg) in frames.iter().enumerate() {
        let what = format!("frame {}", i + 1);
        let pixmap = raster::rasterize(svg, scale, &options, &what).map_err(|e| {
            if e == raster::too_many_shapes(&what) { raster::too_many_shapes_in_frames() } else { e }
        })?;
        let (w, h) = (pixmap.width(), pixmap.height());

        if encoder.is_none() {
            size = (w, h);
            let mut started = gif::Encoder::new(Vec::new(), w as u16, h as u16, &[])
                .map_err(|e| format!("cannot start {path}: {e}"))?;
            started
                .set_repeat(gif::Repeat::Infinite)
                .map_err(|e| format!("cannot set the loop: {e}"))?;
            encoder = Some(started);
        }
        let encoder = encoder.as_mut().expect("opened on the first frame");

        let mut rgba = pixmap.data().to_vec();
        // Per frame rather than one palette for the sequence: a continuous ramp
        // like `plasma` spends most of 256 colors on itself, and a shared palette
        // would band the very gradient the plot exists to show.
        let mut frame = gif::Frame::from_rgba_speed(w as u16, h as u16, &mut rgba, 10);
        frame.delay = delays_cs[i];
        encoder
            .write_frame(&frame)
            .map_err(|e| format!("frame {} could not be written: {e}", i + 1))?;
    }

    let bytes = match encoder {
        Some(encoder) => encoder
            .into_inner()
            .map_err(|e| format!("the GIF could not be finished: {e}"))?,
        None => return Err("there are no frames to write".to_string()),
    };
    std::fs::write(path, bytes).map_err(|e| format!("cannot write {path}: {e}"))?;
    Ok(size)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shapes(n: usize) -> String {
        let mut svg = String::from(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">"#,
        );
        for _ in 0..n {
            svg.push_str(r#"<rect width="1" height="1"/>"#);
        }
        svg.push_str("</svg>");
        svg
    }

    #[test]
    fn a_refused_frame_leaves_the_file_at_the_path_as_it_was() {
        let path = std::env::temp_dir().join(format!("gog-gif-{}.gif", std::process::id()));
        let path = path.to_str().expect("a temporary path in UTF-8");
        std::fs::write(path, b"before").unwrap();
        let e = write(&[shapes(3), shapes(1_000_001)], path, 1.0, &[10, 10]).unwrap_err();
        assert!(e.starts_with("This plot's frames draw more than a million shapes together")
            && !e.contains("frame 2"), "{e}");
        assert_eq!(std::fs::read(path).unwrap(), b"before");
        assert_eq!(write(&[shapes(3), shapes(4)], path, 1.0, &[10, 10]), Ok((10, 10)));
        assert_eq!(&std::fs::read(path).unwrap()[..6], b"GIF89a");
        std::fs::remove_file(path).unwrap();
    }
}
