//! 串口命令解析器
//!
//! 解析 PC 发来的多电机控制命令。
//!
//! ## 命令格式
//! ```text
//! 1110 → 1号电机 正转 10 圈
//! 225  → 2号电机 反转 5 圈
//! 411  → 4号电机 正转 1 圈
//! ```
//!
//! - 第 1 个字符 = 电机编号（`1`~`4`）
//! - 第 2 个字符 = 方向（`1` = 正转，`2` = 反转）
//! - 剩余字符 = 圈数（整数）

use crate::motor::Direction;

/// 解析串口命令
///
/// 返回 `Some((电机号, 方向, 圈数))`，解析失败返回 `None`。
pub fn parse_command(input: &str) -> Option<(u8, Direction, u32)> {
    let bytes = input.as_bytes();

    if bytes.len() < 3 {
        return None;
    }

    // 第 1 个字符 → 电机编号（'1' ~ '4'）
    let motor_id = match bytes[0] {
        b'1'..=b'4' => bytes[0] - b'0',
        _ => return None,
    };

    // 第 2 个字符 → 方向
    let dir = match bytes[1] {
        b'1' => Direction::Cw,
        b'2' => Direction::Ccw,
        _ => return None,
    };

    // 剩余字符 → 圈数
    let revs_str = core::str::from_utf8(&bytes[2..]).ok()?;
    let revs: u32 = revs_str.parse().ok()?;

    // 0 圈无意义
    if revs == 0 {
        return None;
    }

    Some((motor_id, dir, revs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_valid_commands() {
        // 1号正转 10 圈
        assert_eq!(parse_command("1110"), Some((1, Direction::Cw, 10)));
        // 1号正转 1 圈
        assert_eq!(parse_command("111"), Some((1, Direction::Cw, 1)));
        // 2号反转 5 圈
        assert_eq!(parse_command("225"), Some((2, Direction::Ccw, 5)));
        // 4号反转 10 圈
        assert_eq!(parse_command("4210"), Some((4, Direction::Ccw, 10)));
        // 3号正转 100 圈
        assert_eq!(parse_command("31100"), Some((3, Direction::Cw, 100)));
    }

    #[test]
    fn test_parse_invalid_commands() {
        // 电机号超出范围
        assert_eq!(parse_command("5110"), None);
        // 方向无效
        assert_eq!(parse_command("1310"), None);
        // 空字符串
        assert_eq!(parse_command(""), None);
        // 太短
        assert_eq!(parse_command("1"), None);
        assert_eq!(parse_command("11"), None);
        // 0 圈
        assert_eq!(parse_command("110"), None);
        // 非数字圈数
        assert_eq!(parse_command("11abc"), None);
        // 纯字母
        assert_eq!(parse_command("xyz"), None);
    }
}
