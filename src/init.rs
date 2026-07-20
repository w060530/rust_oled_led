//! 硬件初始化模块
//!
//! 负责 STM32F407VG 外设初始化和电机上电使能。

use embassy_stm32::{
    bind_interrupts,
    gpio::{Level, Output, Speed},
    mode::Async,
    usart::{self, Uart, Config as UartConfig},
};
use embassy_time::Timer;

use crate::motor::{MotorBus, SyncMode};

// ━━━ USART1 中断 + DMA 绑定 ━━━
bind_interrupts!(struct IrqsUsart1 {
    USART1 => usart::InterruptHandler<embassy_stm32::peripherals::USART1>;
    DMA2_STREAM5 => embassy_stm32::dma::InterruptHandler<embassy_stm32::peripherals::DMA2_CH5>;
    DMA2_STREAM7 => embassy_stm32::dma::InterruptHandler<embassy_stm32::peripherals::DMA2_CH7>;
});

/// 所有电机地址
const MOTORS: [u8; 4] = [1, 2, 3, 4];

// ═══════════════════════════════════════════════════════════
// 外设初始化
// ═══════════════════════════════════════════════════════════

/// 初始化所有硬件外设，返回 (电机总线, PC串口, LED)
pub fn init_hardware() -> (MotorBus, Uart<'static, Async>, Output<'static>) {
    let p = embassy_stm32::init(Default::default());

    defmt::info!("[HAL] STM32F407VG 初始化完成");

    // ① PC13 板载 LED
    let led = Output::new(p.PC13, Level::Low, Speed::Low);

    // ② UART4 → RS485 电机总线（阻塞模式，只发不收）
    let uart4 = Uart::new_blocking(p.UART4, p.PA1, p.PA0, UartConfig::default()).unwrap();
    let (tx4, _rx4) = uart4.split();

    // ③ RS485 方向控制引脚（PA2）
    let de = Output::new(p.PA2, Level::Low, Speed::High);
    let bus = MotorBus::new(tx4, de);

    // ④ USART1 → PC 串口通信（DMA 异步模式，PA9=TX, PA10=RX）
    let uart1 = Uart::new(
        p.USART1,
        p.PA10,       // RX
        p.PA9,        // TX
        p.DMA2_CH7,   // TX DMA (DMA2 Stream7)
        p.DMA2_CH5,   // RX DMA (DMA2 Stream5)
        IrqsUsart1,
        UartConfig::default(),
    )
    .unwrap();

    (bus, uart1, led)
}

// ═══════════════════════════════════════════════════════════
// 电机初始化
// ═══════════════════════════════════════════════════════════

/// 等待电机上电稳定后依次使能 4 台电机
pub async fn init_motors(bus: &mut MotorBus) {
    defmt::info!("[INIT] 等待电机上电稳定（1s）...");
    Timer::after_millis(1000).await;

    for &addr in &MOTORS {
        defmt::info!("[INIT] 使能电机 #{}...", addr);
        bus.en_control(addr, true, SyncMode::Immediate).unwrap();
        Timer::after_millis(100).await;
    }

    defmt::info!("[INIT] 4 台电机全部就绪！");
    defmt::info!("[HELP] ────────────────────────────────");
    defmt::info!("[HELP] 命令: <电机号><方向><圈数>");
    defmt::info!("[HELP] 电机号: 1~4  方向: 1=正转 2=反转");
    defmt::info!("[HELP] 例: 1110 = 1号正转10圈");
    defmt::info!("[HELP]      225  = 2号反转5圈");
    defmt::info!("[HELP] ────────────────────────────────");
}
