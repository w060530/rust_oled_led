//! 应用任务模块
//!
//! 包含 LED 心跳任务、命令执行和主循环。

use embassy_stm32::{
    gpio::Output,
    mode::Async,
    usart::Uart,
};
use embassy_time::Timer;

use crate::command::parse_command;
use crate::motor::{Direction, MotorBus, PosMode, SyncMode, PULSE_PER_REV};

// ═══════════════════════════════════════════════════════════
// LED 心跳任务
// ═══════════════════════════════════════════════════════════

/// PC13 板载 LED 每 500ms 翻转一次（系统运行指示）
#[embassy_executor::task]
pub async fn blink_task(mut led: Output<'static>) {
    loop {
        led.set_low();
        Timer::after_millis(500).await;
        led.set_high();
        Timer::after_millis(500).await;
    }
}

// ═══════════════════════════════════════════════════════════
// 命令执行
// ═══════════════════════════════════════════════════════════

/// 解析后的命令 → 发送电机帧 → 回复 PC
async fn execute_command(
    bus: &mut MotorBus,
    uart: &mut Uart<'static, Async>,
    motor_id: u8,
    dir: Direction,
    revs: u32,
) {
    let clk = revs * PULSE_PER_REV;
    let dir_str = match dir {
        Direction::Cw => "正转",
        Direction::Ccw => "反转",
    };

    defmt::info!(
        "[EXEC] 电机#{} {} {} 圈 → {} 脉冲",
        motor_id, dir_str, revs, clk
    );

    match bus.pos_control(
        motor_id,
        dir,
        500,                   // 速度 500 RPM
        50,                    // 加速度 50
        clk,                   // 脉冲数
        PosMode::Relative,     // 相对位置模式
        SyncMode::Immediate,   // 立即执行
    ) {
        Ok(()) => {
            defmt::info!("[OK] 命令已发送");
            let _ = uart.write(b"OK\r\n").await;
        }
        Err(e) => {
            defmt::error!("[ERR] RS485 发送失败: {:?}", e);
            let _ = uart.write(b"ERR:UART\r\n").await;
        }
    }
}

// ═══════════════════════════════════════════════════════════
// 主命令循环
// ═══════════════════════════════════════════════════════════

/// 逐字节读取 PC 串口 → 拼命令 → 解析 → 执行
pub async fn command_loop(bus: &mut MotorBus, uart: &mut Uart<'static, Async>) {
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
                    Some((motor_id, dir, revs)) => {
                        execute_command(bus, uart, motor_id, dir, revs).await;
                    }
                    None => {
                        defmt::warn!("[ERR] 无效命令: '{}'", cmd_str);
                        let _ = uart.write(b"ERR:CMD\r\n").await;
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
