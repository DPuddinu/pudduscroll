use pudduscroll_core::{Crop, CropPreset};

pub(super) fn parse_border_color(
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

pub(super) fn parse_photo_placement(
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

pub(super) fn parse_flag(text: &str, line: usize) -> Result<bool, String> {
    match text {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err(format!("line {line}: photo flip")),
    }
}

pub(super) fn parse_channel(text: &str, line: usize) -> Result<u8, String> {
    text.parse::<u8>()
        .map_err(|error| format!("line {line}: border color: {error}"))
}

pub(super) fn parse_photo_size(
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

pub(super) fn after_quoted(text: &str) -> Option<&str> {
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

pub(super) fn parse_f32(text: &str) -> Result<f32, String> {
    let value = text
        .parse::<f32>()
        .map_err(|error| format!("expected a number, got {text}: {error}"))?;
    if value.is_finite() {
        Ok(value)
    } else {
        Err(format!("invalid number {text}"))
    }
}

pub(super) fn parse_line_f32(token: &str, line: usize) -> Result<f32, String> {
    parse_f32(token).map_err(|error| format!("line {line}: {error}"))
}

pub(super) fn next_f32(
    parts: &mut std::str::SplitWhitespace<'_>,
    line: usize,
    label: &str,
) -> Result<f32, String> {
    let token = parts
        .next()
        .ok_or_else(|| format!("line {line}: {label}"))?;
    parse_line_f32(token, line)
}

pub(super) fn next_opt_f32(
    parts: &mut std::str::SplitWhitespace<'_>,
    line: usize,
    default: f32,
) -> Result<f32, String> {
    match parts.next() {
        Some(token) => parse_line_f32(token, line),
        None => Ok(default),
    }
}

pub(super) fn next_opt_flag(
    parts: &mut std::str::SplitWhitespace<'_>,
    line: usize,
) -> Result<bool, String> {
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

pub(super) fn preset_from(token: &str) -> Option<CropPreset> {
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
