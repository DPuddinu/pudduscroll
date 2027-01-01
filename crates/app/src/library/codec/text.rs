use pudduscroll_core::{AspectRatio, CANVAS_PRESETS, Crop, CropPreset, FrameId};

use super::build::{FrameBuild, PhotoBuild};

pub(in crate::library) fn split_word(line: &str) -> (&str, &str) {
    let line = line.trim();
    line.split_once(char::is_whitespace)
        .map_or((line, ""), |(word, rest)| (word, rest.trim()))
}

pub(super) fn parse_u64(text: &str, line: usize) -> Result<u64, String> {
    let token = split_word(text).0;
    token
        .parse::<u64>()
        .map_err(|error| format!("line {line}: expected a number: {error}"))
}

pub(super) fn parse_ratio(text: &str, line: usize) -> Result<AspectRatio, String> {
    let (width, height) = split_word(text);
    let width = parse_u64(width, line)? as u32;
    let height = parse_u64(height, line)? as u32;
    CANVAS_PRESETS
        .into_iter()
        .find(|preset| preset.width == width && preset.height == height)
        .ok_or_else(|| format!("line {line}: unknown canvas aspect"))
}

#[expect(
    clippy::many_single_char_names,
    reason = "frame records use x, y, w, h, and z"
)]
pub(super) fn parse_frame(text: &str, line: usize) -> Result<FrameBuild, String> {
    let mut parts = text.split_whitespace();
    let id = parts
        .next()
        .ok_or_else(|| format!("line {line}: frame id"))?
        .parse::<u64>()
        .map_err(|error| format!("line {line}: frame id: {error}"))?;
    let x = next_f32(&mut parts, line, "frame value")?;
    let y = next_f32(&mut parts, line, "frame value")?;
    let w = next_f32(&mut parts, line, "frame value")?;
    let h = next_f32(&mut parts, line, "frame value")?;
    let z = parts
        .next()
        .ok_or_else(|| format!("line {line}: frame layer"))?
        .parse::<i32>()
        .map_err(|error| format!("line {line}: frame layer: {error}"))?;
    let border = next_opt_f32(&mut parts, line, 0.0)?.clamp(0.0, 1.0);
    let border_color = parse_border_color(&mut parts, line)?;
    let rotation = next_opt_f32(&mut parts, line, 0.0)?;
    Ok(FrameBuild {
        id: FrameId(id),
        x,
        y,
        w,
        h,
        z,
        border,
        border_color,
        rotation,
        photo: None,
    })
}

pub(super) fn parse_photo(text: &str, line: usize) -> Result<PhotoBuild, String> {
    let name = parse_quoted(text, line)?;
    let rest = after_quoted(text).ok_or_else(|| format!("line {line}: photo values"))?;
    let mut parts = rest.split_whitespace();
    let (image_width, image_height) = parse_photo_size(&mut parts, line)?;
    let (pan_x, pan_y, crop) = parse_photo_placement(&mut parts, line, next_f32)?;
    let preset_tok = parts
        .next()
        .ok_or_else(|| format!("line {line}: photo value"))?;
    let preset = preset_from(preset_tok).ok_or_else(|| format!("line {line}: crop preset"))?;
    let ext = parts
        .next()
        .ok_or_else(|| format!("line {line}: photo value"))?
        .to_string();
    let rotation = next_opt_f32(&mut parts, line, 0.0)?;
    let zoom = next_opt_f32(&mut parts, line, 1.0)?;
    let flip_x = next_opt_flag(&mut parts, line)?;
    let flip_y = next_opt_flag(&mut parts, line)?;
    Ok(PhotoBuild {
        name,
        image_width,
        image_height,
        pan_x,
        pan_y,
        crop,
        preset,
        ext,
        rotation,
        zoom,
        flip_x,
        flip_y,
        source: None,
        file: None,
    })
}

fn parse_border_color(
    parts: &mut std::str::SplitWhitespace<'_>,
    line: usize,
) -> Result<[u8; 4], String> {
    let Some(red) = parts.next() else {
        return Ok([255, 255, 255, 255]);
    };
    let green = parts
        .next()
        .ok_or_else(|| format!("line {line}: border color"))?;
    let blue = parts
        .next()
        .ok_or_else(|| format!("line {line}: border color"))?;
    Ok([
        parse_channel(red, line)?,
        parse_channel(green, line)?,
        parse_channel(blue, line)?,
        255,
    ])
}

fn parse_photo_placement(
    parts: &mut std::str::SplitWhitespace<'_>,
    line: usize,
    next_f32: impl Fn(&mut std::str::SplitWhitespace<'_>, usize, &str) -> Result<f32, String>,
) -> Result<(f32, f32, Crop), String> {
    let pan_x = next_f32(parts, line, "photo value")?;
    let pan_y = next_f32(parts, line, "photo value")?;
    let crop = Crop {
        x: next_f32(parts, line, "photo value")?,
        y: next_f32(parts, line, "photo value")?,
        w: next_f32(parts, line, "photo value")?,
        h: next_f32(parts, line, "photo value")?,
    };
    Ok((pan_x, pan_y, crop))
}

fn parse_flag(text: &str, line: usize) -> Result<bool, String> {
    match text {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err(format!("line {line}: photo flip")),
    }
}

fn parse_channel(text: &str, line: usize) -> Result<u8, String> {
    text.parse::<u8>()
        .map_err(|error| format!("line {line}: border color: {error}"))
}

fn parse_photo_size(
    parts: &mut std::str::SplitWhitespace<'_>,
    line: usize,
) -> Result<(u32, u32), String> {
    let parse_dim = |tok: Option<&str>| -> Result<u32, String> {
        tok.ok_or_else(|| format!("line {line}: photo value"))?
            .parse::<u32>()
            .map_err(|error| format!("line {line}: photo size: {error}"))
    };
    Ok((parse_dim(parts.next())?, parse_dim(parts.next())?))
}

fn after_quoted(text: &str) -> Option<&str> {
    let text = text.trim();
    if !text.starts_with('"') {
        return None;
    }
    let mut escaped = false;
    for (index, ch) in text.char_indices().skip(1) {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '"' => return Some(text[index + ch.len_utf8()..].trim()),
            _ => {}
        }
    }
    None
}

pub(super) fn preset_token(preset: CropPreset) -> &'static str {
    match preset {
        CropPreset::Original => "original",
        CropPreset::Square => "square",
        CropPreset::FourFive => "fourfive",
        CropPreset::ThreeFour => "threefour",
        CropPreset::ThreeTwo => "threetwo",
        CropPreset::SixteenNine => "sixteenine",
        CropPreset::NineSixteen => "ninesixteen",
        CropPreset::Freehand => "freehand",
    }
}

fn parse_f32(text: &str) -> Result<f32, String> {
    let value = text
        .parse::<f32>()
        .map_err(|error| format!("expected a number, got {text}: {error}"))?;
    if value.is_finite() {
        Ok(value)
    } else {
        Err(format!("invalid number {text}"))
    }
}

fn parse_line_f32(token: &str, line: usize) -> Result<f32, String> {
    parse_f32(token).map_err(|error| format!("line {line}: {error}"))
}

fn next_f32(
    parts: &mut std::str::SplitWhitespace<'_>,
    line: usize,
    label: &str,
) -> Result<f32, String> {
    let token = parts
        .next()
        .ok_or_else(|| format!("line {line}: {label}"))?;
    parse_line_f32(token, line)
}

fn next_opt_f32(
    parts: &mut std::str::SplitWhitespace<'_>,
    line: usize,
    default: f32,
) -> Result<f32, String> {
    match parts.next() {
        Some(token) => parse_line_f32(token, line),
        None => Ok(default),
    }
}

fn next_opt_flag(parts: &mut std::str::SplitWhitespace<'_>, line: usize) -> Result<bool, String> {
    match parts.next() {
        Some(token) => parse_flag(token, line),
        None => Ok(false),
    }
}

pub(super) fn parse_quoted(text: &str, line: usize) -> Result<String, String> {
    let text = text.trim();
    if !text.starts_with('"') {
        return Err(format!("line {line}: expected a quoted name"));
    }
    let mut out = String::new();
    let mut chars = text[1..].chars();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => {
                let Some(next) = chars.next() else {
                    return Err(format!("line {line}: bad escape"));
                };
                out.push(next);
            }
            '"' => return Ok(out),
            other => out.push(other),
        }
    }
    Err(format!("line {line}: unterminated name"))
}

fn preset_from(token: &str) -> Option<CropPreset> {
    Some(match token {
        "original" => CropPreset::Original,
        "square" => CropPreset::Square,
        "fourfive" => CropPreset::FourFive,
        "threefour" => CropPreset::ThreeFour,
        "threetwo" => CropPreset::ThreeTwo,
        "sixteenine" => CropPreset::SixteenNine,
        "ninesixteen" => CropPreset::NineSixteen,
        "freehand" => CropPreset::Freehand,
        _ => return None,
    })
}
