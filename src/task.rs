//! 应用任务模块
//!
//! 包含底盘命令执行和主循环。

use embassy_stm32::mode::Async;
use embassy_stm32::usart::Uart;

use crate::command::{parse_command, parse_motor_test_cmd, parse_immediate_motor_test_cmd};
use crate::init::Chassis;
use crate::system::chassis::move_task::MoveDirection;

// ═══════════════════════════════════════════════════════════
// 底盘命令执行
// ═══════════════════════════════════════════════════════════

/// 解析后的命令 → 底盘运动 → 回复 PC
async fn execute_move(
    chassis: &mut Chassis,
    uart: &mut Uart<'static, Async>,
    dir: MoveDirection,
    value: f32,
) {
    let dir_str = match dir {
        MoveDirection::Forward => "前进",
        MoveDirection::Backward => "后退",
        MoveDirection::Left => "左移",
        MoveDirection::Right => "右移",
        MoveDirection::RotateLeft => "左转",
        MoveDirection::RotateRight => "右转",
        MoveDirection::LeftForward => "左前",
        MoveDirection::RightForward => "右前",
        MoveDirection::LeftBackward => "左后",
        MoveDirection::RightBackward => "右后",
    };

    let unit = if matches!(dir, MoveDirection::RotateLeft | MoveDirection::RotateRight) {
        "°"
    } else {
        "mm"
    };

    defmt::info!("[EXEC] {} {}{}", dir_str, value, unit);

    match chassis.run_task(dir, value) {
        Ok(info) => {
            let duration = chassis.estimate_duration(info);
            defmt::info!(
                "[OK] 已执行, 预估 {}ms (加速{}ms 匀速{}ms 减速{}ms)",
                duration.total_millis,
                duration.acceleration_millis,
                duration.cruise_millis,
                duration.deceleration_millis
            );

            // 发送 OK + 预估时间
            let mut buf = [0u8; 32];
            let len = format_ok(&mut buf, duration.total_millis);
            let _ = uart.write(&buf[..len]).await;
        }
        Err(e) => {
            defmt::error!("[ERR] RS485 发送失败: {:?}", e);
            let _ = uart.write(b"ERR:UART\r\n").await;
        }
    }
}

/// 格式化 "OK 1500ms\r\n" 到 buffer，返回字节数
fn format_ok(buf: &mut [u8], ms: u32) -> usize {
    let prefix = b"OK ";
    let suffix = b"ms\r\n";
    let mut pos = 0;

    buf[pos..pos + prefix.len()].copy_from_slice(prefix);
    pos += prefix.len();

    // 简易 u32 → 字符串
    let mut num_buf = [0u8; 10];
    let mut n = ms;
    let mut num_len = 0;
    if n == 0 {
        num_buf[0] = b'0';
        num_len = 1;
    } else {
        while n > 0 {
            num_buf[num_len] = b'0' + (n % 10) as u8;
            n /= 10;
            num_len += 1;
        }
        // 反转
        let mut i = 0;
        let mut j = num_len - 1;
        while i < j {
            num_buf.swap(i, j);
            i += 1;
            j -= 1;
        }
    }

    buf[pos..pos + num_len].copy_from_slice(&num_buf[..num_len]);
    pos += num_len;
    buf[pos..pos + suffix.len()].copy_from_slice(suffix);
    pos += suffix.len();
    pos
}

// ═══════════════════════════════════════════════════════════
// 主命令循环
// ═══════════════════════════════════════════════════════════

/// 逐字节读取 PC 串口 → 拼命令 → 解析 → 执行
pub async fn command_loop(chassis: &mut Chassis, uart: &mut Uart<'static, Async>) {
    let mut buf = [0u8; 16];
    let mut idx = 0;

    loop {
        let mut byte = [0u8; 1];

        match uart.read(&mut byte).await {
            Ok(_) => {}
            Err(e) => {
                defmt::error!("[UART1] 读取错误: {:?}", e);
                continue;
            }
        }

        let ch = byte[0];

        if ch == b'\r' || ch == b'\n' {
            if idx > 0 {
                let cmd_str = core::str::from_utf8(&buf[..idx]).unwrap_or("");
                defmt::debug!("[CMD] 收到: '{}'", cmd_str);

                match parse_command(cmd_str) {
                    Some((dir, value)) => {
                        execute_move(chassis, uart, dir, value).await;
                    }
                    None => {
                        // 如果不是底盘命令，尝试解析电机测试命令
                        match parse_motor_test_cmd(cmd_str) {
                            Some((motor_id, dir, pulses)) => {
                                let dir_str = if dir { "正转" } else { "反转" };
                                defmt::info!(
                                    "[TEST] 电机{} {} {}脉冲",
                                    motor_id,
                                    dir_str,
                                    pulses
                                );

                                match chassis.single_motor_move(motor_id, dir, pulses) {
                                    Ok(_) => {
                                        defmt::info!("[TEST] OK");
                                        let _ = uart.write(b"OK\r\n").await;
                                    }
                                    Err(e) => {
                                        defmt::error!("[TEST] ERR: {:?}", e);
                                        let _ = uart.write(b"ERR:UART\r\n").await;
                                    }
                                }
                            }
                            None => {
                                // 尝试 I 命令（立即执行）
                                match parse_immediate_motor_test_cmd(cmd_str) {
                                    Some((motor_id, dir, pulses)) => {
                                        let dir_str = if dir { "正转" } else { "反转" };
                                        defmt::info!("[I-TEST] 电机{} {} {}脉冲", motor_id, dir_str, pulses);
                                        match chassis.single_motor_move_immediate(motor_id, dir, pulses) {
                                            Ok(_) => {
                                                defmt::info!("[I-TEST] OK");
                                                let _ = uart.write(b"OK\r\n").await;
                                            }
                                            Err(e) => {
                                                defmt::error!("[I-TEST] ERR: {:?}", e);
                                                let _ = uart.write(b"ERR:UART\r\n").await;
                                            }
                                        }
                                    }
                                    None => {
                                        defmt::warn!("[ERR] 无效命令: '{}'", cmd_str);
                                        let _ = uart.write(b"ERR:CMD\r\n").await;
                                    }
                                }
                            }
                        }
                    }
                }
                idx = 0;
            }
        } else if idx < buf.len() {
            buf[idx] = ch;
            idx += 1;
        }
    }
}
