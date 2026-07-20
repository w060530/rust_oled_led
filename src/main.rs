#![no_main]
#![no_std]

use dianji as _; // global logger + panic handler

mod command;
mod init;
mod motor;
mod task;

use embassy_executor::Spawner;

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    defmt::println!("═══════════════════════════════════");
    defmt::println!("  电机控制 — STM32F407VG + RS485  ");
    defmt::println!("  USART1(PC) ←→ UART4(4×电机)     ");
    defmt::println!("═══════════════════════════════════");

    // ── 硬件初始化 ──
    let (mut bus, mut uart1, led) = init::init_hardware();

    // ── LED 心跳 ──
    spawner.spawn(task::blink_task(led).unwrap());
    defmt::info!("[TASK] LED 心跳任务已启动");

    // ── 电机初始化 ──
    init::init_motors(&mut bus).await;

    // ── 主循环 ──
    task::command_loop(&mut bus, &mut uart1).await;
}
