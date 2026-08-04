//! 串口命令解析器 — 底盘级命令
//!
//! ## 命令格式
//! ```text
//! F100  → 前进 100mm        L100  → 左移 100mm
//! B100  → 后退 100mm        R100  → 右移 100mm
//! A90   → 左转 90°          C90   → 右转 90°
//! LF100 → 左前斜向 100mm    RF100 → 右前斜向 100mm
//! LB100 → 左后斜向 100mm    RB100 → 右后斜向 100mm
//! ```

use crate::system::chassis::move_task::MoveDirection;

/// 解析电机单独测试命令 M<电机号><方向><脉冲数>
///
/// 例: M11100 → 电机1, 正转, 100脉冲
/// 方向: 1=正转(CW), 2=反转(CCW)
pub fn parse_motor_test_cmd(input: &str) -> Option<(u8, bool, u32)> {
    let s = input.trim();
    if s.len() < 4 || s.as_bytes()[0] != b'M' {
        return None;
    }

    let motor_id = match s.as_bytes()[1] {
        b'1'..=b'4' => s.as_bytes()[1] - b'0',
        _ => return None,
    };

    let dir = match s.as_bytes()[2] {
        b'1' => true,  // CW (正转)
        b'2' => false, // CCW (反转)
        _ => return None,
    };

    let pulses: u32 = core::str::from_utf8(&s.as_bytes()[3..]).ok()?.parse().ok()?;

    if pulses == 0 {
        return None;
    }

    Some((motor_id, dir, pulses))
}

/// 解析电机立即执行命令 I<电机号><方向><脉冲数>
/// 与 M 命令格式相同，但使用 SyncMode::Immediate（不缓存，不依赖广播触发）
pub fn parse_immediate_motor_test_cmd(input: &str) -> Option<(u8, bool, u32)> {
    let s = input.trim();
    if s.len() < 4 || s.as_bytes()[0] != b'I' {
        return None;
    }

    let motor_id = match s.as_bytes()[1] {
        b'1'..=b'4' => s.as_bytes()[1] - b'0',
        _ => return None,
    };

    let dir = match s.as_bytes()[2] {
        b'1' => true,
        b'2' => false,
        _ => return None,
    };

    let pulses: u32 = core::str::from_utf8(&s.as_bytes()[3..]).ok()?.parse().ok()?;
    if pulses == 0 {
        return None;
    }
    Some((motor_id, dir, pulses))
}

/// 解析底盘命令
///
/// 返回 `Some((方向, 距离))`，解析失败返回 `None`。
pub fn parse_command(input: &str) -> Option<(MoveDirection, f32)> {
    let s = input.trim();
    if s.len() < 2 {
        return None;
    }

    let bytes = s.as_bytes();

    // 单字符方向
    if bytes.len() >= 2 {
        let (dir, rest) = match bytes[0] {
            b'F' => (MoveDirection::Forward, &bytes[1..]),
            b'B' => (MoveDirection::Backward, &bytes[1..]),
            b'L' => {
                if bytes.len() >= 3 && bytes[1] == b'F' {
                    (MoveDirection::LeftForward, &bytes[2..])
                } else if bytes.len() >= 3 && bytes[1] == b'B' {
                    (MoveDirection::LeftBackward, &bytes[2..])
                } else {
                    (MoveDirection::Left, &bytes[1..])
                }
            }
            b'R' => {
                if bytes.len() >= 3 && bytes[1] == b'F' {
                    (MoveDirection::RightForward, &bytes[2..])
                } else if bytes.len() >= 3 && bytes[1] == b'B' {
                    (MoveDirection::RightBackward, &bytes[2..])
                } else {
                    (MoveDirection::Right, &bytes[1..])
                }
            }
            b'A' => (MoveDirection::RotateLeft, &bytes[1..]),
            b'C' => (MoveDirection::RotateRight, &bytes[1..]),
            _ => return None,
        };

        if rest.is_empty() {
            return None;
        }

        let num_str = core::str::from_utf8(rest).ok()?;
        let value: f32 = num_str.parse().ok()?;

        if value <= 0.0 {
            return None;
        }

        return Some((dir, value));
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_forward() {
        assert!(matches!(
            parse_command("F100"),
            Some((MoveDirection::Forward, 100.0))
        ));
    }

    #[test]
    fn test_backward() {
        assert!(matches!(
            parse_command("B50"),
            Some((MoveDirection::Backward, 50.0))
        ));
    }

    #[test]
    fn test_left() {
        assert!(matches!(
            parse_command("L200"),
            Some((MoveDirection::Left, 200.0))
        ));
    }

    #[test]
    fn test_right() {
        assert!(matches!(
            parse_command("R150"),
            Some((MoveDirection::Right, 150.0))
        ));
    }

    #[test]
    fn test_rotate_left() {
        assert!(matches!(
            parse_command("A90"),
            Some((MoveDirection::RotateLeft, 90.0))
        ));
    }

    #[test]
    fn test_rotate_right() {
        assert!(matches!(
            parse_command("C180"),
            Some((MoveDirection::RotateRight, 180.0))
        ));
    }

    #[test]
    fn test_left_forward() {
        assert!(matches!(
            parse_command("LF100"),
            Some((MoveDirection::LeftForward, 100.0))
        ));
    }

    #[test]
    fn test_right_forward() {
        assert!(matches!(
            parse_command("RF100"),
            Some((MoveDirection::RightForward, 100.0))
        ));
    }

    #[test]
    fn test_left_backward() {
        assert!(matches!(
            parse_command("LB100"),
            Some((MoveDirection::LeftBackward, 100.0))
        ));
    }

    #[test]
    fn test_right_backward() {
        assert!(matches!(
            parse_command("RB100"),
            Some((MoveDirection::RightBackward, 100.0))
        ));
    }

    #[test]
    fn test_invalid() {
        assert_eq!(parse_command(""), None);
        assert_eq!(parse_command("X100"), None);
        assert_eq!(parse_command("F0"), None);
        assert_eq!(parse_command("F"), None);
        assert_eq!(parse_command("A"), None);
    }
}
