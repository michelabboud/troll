use serde::{Deserialize, Deserializer};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

const INVALID_LEASED_AT: &str = "leased_at must be an RFC 3339 timestamp";

pub(crate) fn deserialize_leased_at<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<OffsetDateTime>, D::Error> {
    parse_leased_at(&String::deserialize(deserializer)?)
        .map(Some)
        .map_err(serde::de::Error::custom)
}

pub(crate) fn deserialize_required_leased_at<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<OffsetDateTime, D::Error> {
    let value = String::deserialize(deserializer)
        .map_err(|error| serde::de::Error::custom(format!("leased_at: {error}")))?;
    parse_leased_at(&value).map_err(|error| serde::de::Error::custom(format!("leased_at: {error}")))
}

pub(crate) fn parse_leased_at(value: &str) -> Result<OffsetDateTime, &'static str> {
    // The RFC 3339 parser accepts some spellings that would lose precision.
    if !valid_leased_at_format(value.as_bytes()) {
        return Err(INVALID_LEASED_AT);
    }
    OffsetDateTime::parse(value, &Rfc3339).map_err(|_| INVALID_LEASED_AT)
}

fn valid_leased_at_format(value: &[u8]) -> bool {
    let Some((date_time, suffix)) = value.split_at_checked("YYYY-MM-DDThh:mm:ss".len()) else {
        return false;
    };
    if !date_time
        .iter()
        .enumerate()
        .all(|(index, &byte)| match index {
            4 | 7 => byte == b'-',
            10 => matches!(byte, b'T' | b't'),
            13 | 16 => byte == b':',
            17 => matches!(byte, b'0'..=b'5'), // Tens digit of seconds.
            _ => byte.is_ascii_digit(),
        })
    {
        return false;
    }
    let offset = if let [b'.', fraction_and_offset @ ..] = suffix {
        let digits = fraction_and_offset
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        if !(1..=9).contains(&digits) {
            return false;
        }
        &fraction_and_offset[digits..]
    } else {
        suffix
    };
    matches!(
        offset,
        [b'Z' | b'z']
            | [
                b'+' | b'-',
                b'0'..=b'9',
                b'0'..=b'9',
                b':',
                b'0'..=b'9',
                b'0'..=b'9'
            ]
    )
}
