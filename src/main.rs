#![no_main]
#![no_std]

use dianji as _; // global logger + panic handler

mod command;
mod component;
mod init;
mod system;
mod task;

use embassy_executor::Spawner;

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    defmt::println!("═══════════════════════════════════════");
    defmt::println!("  麦克纳姆轮底盘 — STM32F407VG + RS485");
    defmt::println!("  USART1(PC) ←→ UART4(4×Emm_V5 电机)  ");
    defmt::println!("═══════════════════════════════════════");

    // ── 硬件初始化 ──
    let (mut chassis, mut uart1) = init::init_hardware();

    // ── 底盘初始化 + 电机自检 ──
    init::init_chassis(&mut chassis).await;

    // ── 主循环 ──
    task::command_loop(&mut chassis, &mut uart1).await;
}
