#![no_main]
#![no_std]

use led as _; // global logger + panicking-behavior + memory layout

use stm32f1xx_hal::{
    i2c::{DutyCycle, I2c, Mode},
    pac,
    prelude::*,
    rcc::Config,
};

use ssd1306::{prelude::*, I2CDisplayInterface, Ssd1306};
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::BinaryColor,
    prelude::*,
    text::{Baseline, Text},
};

#[cortex_m_rt::entry]
fn main() -> ! {
    defmt::println!("OLED Hello World — STM32F103C8T6");

    let mut dp = pac::Peripherals::take().unwrap();

    // 1. 拆分 GPIO 和 AFIO（必须先于 RCC freeze，因为需要 &mut dp.RCC）
    let _afio = dp.AFIO.constrain(&mut dp.RCC);
    let mut gpiob = dp.GPIOB.split(&mut dp.RCC);
    let scl = gpiob.pb6.into_alternate_open_drain(&mut gpiob.crl);
    let sda = gpiob.pb7.into_alternate_open_drain(&mut gpiob.crl);

    // 2. 配置时钟：默认 HSI 8MHz
    let mut flash = dp.FLASH.constrain();
    let mut rcc = dp.RCC.freeze(Config::default(), &mut flash.acr);

    // 3. 初始化 I2C1，400kHz Fast Mode（直接用 embedded-hal 1.0！）
    let i2c = I2c::new(
        dp.I2C1,
        (scl, sda),
        Mode::fast(400.kHz(), DutyCycle::Ratio2to1),
        &mut rcc,
    );

    // 4. 创建 SSD1306 显示接口 (128×64)
    let interface = I2CDisplayInterface::new(i2c);
    let mut display = Ssd1306::new(
        interface,
        ssd1306::size::DisplaySize128x64,
        ssd1306::rotation::DisplayRotation::Rotate0,
    )
    .into_buffered_graphics_mode();

    display.init().unwrap();

    // 5. 文字样式: 6×10 像素 ASCII 字体，白色
    let text_style = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);

    // 6. 清除缓冲区 → 绘制文字 → 刷新到屏幕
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

    defmt::println!("OLED 显示完成！");

    loop {
        cortex_m::asm::delay(8_000_000);
    }
}
