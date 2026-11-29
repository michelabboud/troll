use std::fmt;

use time::SignedDuration;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParseDurationError {
    InvalidFormat,
    Zero,
    Overflow,
}

impl fmt::Display for ParseDurationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidFormat => "expected a positive integer followed by s, m, h or d",
            Self::Zero => "duration must be positive",
            Self::Overflow => "duration is too large",
        })
    }
}

impl std::error::Error for ParseDurationError {}

/// Parse a positive count of seconds (`s`), minutes (`m`), hours (`h`) or days (`d`).
pub fn parse_duration(input: &str) -> Result<SignedDuration, ParseDurationError> {
    let Some((unit, digits)) = input.as_bytes().split_last() else {
        return Err(ParseDurationError::InvalidFormat);
    };
    let seconds_per_unit = match unit {
        b's' => SignedDuration::SECOND,
        b'm' => SignedDuration::MINUTE,
        b'h' => SignedDuration::HOUR,
        b'd' => SignedDuration::DAY,
        _ => return Err(ParseDurationError::InvalidFormat),
    }
    .whole_seconds();

    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return Err(ParseDurationError::InvalidFormat);
    }
    let count: i64 = input[..digits.len()]
        .parse()
        .map_err(|_| ParseDurationError::Overflow)?;
    if count == 0 {
        return Err(ParseDurationError::Zero);
    }
    count
        .checked_mul(seconds_per_unit)
        .map(SignedDuration::seconds)
        .ok_or(ParseDurationError::Overflow)
}
