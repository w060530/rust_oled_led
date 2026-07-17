#![no_main]
#![no_std]

use led as _; // global logger + panic handler

use embassy_executor::Spawner;
use embassy_stm32::{
    gpio::{Level, Output, Speed},
    i2c::I2c,
};
use embassy_time::Timer;

use ssd1306::{prelude::*, I2CDisplayInterface, Ssd1306};
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::BinaryColor,
    prelude::*,
    text::{Baseline, Text},
};

/// 任务 1：PC13 LED 闪烁（每 500ms 翻转一次）
#[embassy_executor::task]
async fn blink_task(mut led: Output<'static>) {
    loop {
        led.set_low();
        Timer::after_millis(500).await;
        led.set_high();
        Timer::after_millis(500).await;
    }
}

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    defmt::println!("OLED + LED — Embassy 异步并发启动");

    // 一次性获取所有外设（不需要手动 split/freeze）
    let p = embassy_stm32::init(Default::default());

    // 1. 阻塞模式 I2C（兼容 ssd1306 同步驱动）
    let i2c = I2c::new_blocking(
        p.I2C1,
        p.PB6,
        p.PB7,
        embassy_stm32::i2c::Config::default(),
    );

    // 2. 初始化 SSD1306 OLED（128×64）
    let interface = I2CDisplayInterface::new(i2c);
    let mut display = Ssd1306::new(
        interface,
        ssd1306::size::DisplaySize128x64,
        ssd1306::rotation::DisplayRotation::Rotate0,
    )
    .into_buffered_graphics_mode();

    display.init().unwrap();
    defmt::println!("OLED 初始化完成");

    // 3. 启动 LED 闪烁任务（独立运行，不与 OLED 互相阻塞）
    let led = Output::new(p.PC13, Level::Low, Speed::Low);
    let token = blink_task(led).unwrap();
    spawner.spawn(token);
    defmt::println!("LED 闪烁任务已启动");

    // 4. OLED 动态显示：每 2 秒交替显示两段文字
    let text_style = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);

    loop {
        // 显示第一段文字
        display.clear(BinaryColor::Off).unwrap();
        Text::with_baseline(
            "Hello World!",
            Point::new(15, 28),
            text_style,
            Baseline::Top,
        )
        .draw(&mut display)
        .unwrap();
        display.flush().unwrap();

        Timer::after_secs(2).await;

        // 显示第二段文字
        display.clear(BinaryColor::Off).unwrap();
        Text::with_baseline(
            "Embassy Async!",
            Point::new(10, 28),
            text_style,
            Baseline::Top,
        )
        .draw(&mut display)
        .unwrap();
        display.flush().unwrap();

        Timer::after_secs(2).await;
    }
}
