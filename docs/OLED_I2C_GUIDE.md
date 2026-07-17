# OLED I2C 显示指南 — STM32F103C8T6 + SSD1306

> 本文档记录将项目从 LED 闪烁改造为 OLED 显示 "Hello World!" 的全过程，
> 重点对比 Rust 与 C 语言操作 I2C 的区别。

---

## 1. 硬件接线

| OLED 引脚 | STM32F103C8T6 引脚 | 说明 |
|-----------|-------------------|------|
| **GND**   | GND               | 共地 |
| **VCC**   | 3.3V              | 供电（3.3V） |
| **SCL**   | **PB6**           | I2C1 时钟线 |
| **SDA**   | **PB7**           | I2C1 数据线 |

> STM32F103C8T6 的 I2C1 默认引脚就是 PB6/PB7（不需重映射）。

---

## 2. 依赖一览（改造后）

| Crate | 版本 | 用途 |
|-------|------|------|
| `stm32f1xx-hal` | **0.11.0** | STM32F1 HAL（支持 embedded-hal 1.0） |
| `ssd1306` | 0.10.0 | SSD1306 OLED 驱动（I2C 模式） |
| `embedded-graphics` | 0.8.2 | 跨平台 2D 图形库（字体 + 绘制） |
| `embedded-hal` | 1.0 | 嵌入式硬件抽象层（由依赖自动引入） |
| `cortex-m` | 0.7 | ARM Cortex-M 核心外设 |
| `cortex-m-rt` | 0.7 | 运行时 + 中断向量表 |
| `defmt` | 1.1 | 嵌入式日志 |
| `defmt-rtt` | 1.0 | 通过调试器传输日志 |

### 关键决策：stm32f1xx-hal 0.10.0 → 0.11.0

| 原因 | 说明 |
|------|------|
| **为什么升级** | 0.10.0 只支持 `embedded-hal` 0.2，而 `ssd1306` 0.9+ 需要 `embedded-hal` 1.0 |
| **0.11.0 的变化** | `rt` feature 被移除、`freeze()` API 变化、I2C 构造改为 `I2c::new()` |
| **带来的好处** | 可以直接使用 embedded-hal 1.0，不需要任何适配器 |

---

## 3. Rust vs C：I2C 通信核心区别

### 3.1 初始化流程对比

**C 语言（STM32 HAL 库）**：
```c
// C: 手动管理所有细节
__HAL_RCC_GPIOB_CLK_ENABLE();   // ① 手动开启 GPIO 时钟
__HAL_RCC_I2C1_CLK_ENABLE();    // ② 手动开启 I2C 时钟

GPIO_InitTypeDef GPIO_Init = {0};
GPIO_Init.Pin = GPIO_PIN_6 | GPIO_PIN_7;
GPIO_Init.Mode = GPIO_MODE_AF_OD;  // ③ 手动指定复用开漏模式
GPIO_Init.Speed = GPIO_SPEED_FREQ_HIGH;
HAL_GPIO_Init(GPIOB, &GPIO_Init);

I2C_HandleTypeDef hi2c1 = {0};
hi2c1.Instance = I2C1;
hi2c1.Init.ClockSpeed = 400000;  // ④ 手动指定频率
hi2c1.Init.DutyCycle = I2C_DUTYCYCLE_2;
HAL_I2C_Init(&hi2c1);           // ⑤ 容易忘记检查返回值
```

**Rust（stm32f1xx-hal + ssd1306）**：
```rust
// Rust: 类型系统保证正确性
let mut rcc = dp.RCC.freeze(Config::default(), &mut flash.acr);  // ① 时钟树自动配置

let scl = gpiob.pb6.into_alternate_open_drain(&mut gpiob.crl);  // ② 类型状态约束
let sda = gpiob.pb7.into_alternate_open_drain(&mut gpiob.crl);  //    编译期防止误用

let i2c = I2c::new(              // ③ 所有权转移，自动开启 I2C 时钟
    dp.I2C1,
    (scl, sda),
    Mode::fast(400.kHz(), DutyCycle::Ratio2to1),
    &mut rcc,
);

let interface = I2CDisplayInterface::new(i2c);  // ④ i2c 所有权移入，不会意外重用
```

### 3.2 安全机制对比

| 维度 | C 语言 | Rust |
|------|--------|------|
| **引脚安全** | 任何 GPIO 都可传入，配错 → 运行时 bug | `into_alternate_open_drain()` 是类型状态方法，PB6/PB7 才能实现 `RInto<I2C1::Scl/Sda>` |
| **时钟管理** | 忘记开启时钟 → 外设无响应，无编译警告 | `I2c::new()` 自动 `enable()` + `reset()`，`Rcc` 生命周期约束访问顺序 |
| **所有权** | I2C 句柄可被多处同时操作 → 数据竞争 | `i2c` 所有权移入 `ssd1306`，外部无法再访问同一条总线 |
| **错误处理** | `HAL_OK`/`HAL_ERROR` 返回值，常被忽略 | `Result<(), Error>` 强制处理或用 `unwrap()` 显式 panic |
| **并发保护** | 没有任何编译器保护 | 所有权系统在编译期排除数据竞争 |

### 3.3 核心模式：类型状态机（Type State Pattern）

```rust
// Rust 的 GPIO 引脚是一个状态机：
Pin<PB6, Input>                         // 默认输入状态
  .into_alternate_open_drain(crl)       // 转换为复用开漏 → 只能用作 I2C SCL
  // 此后 PB6 就不能被误配置为推挽输出或普通输入了

// 这个转换在 C 里就是写一个寄存器位，编译器没法帮你检查
```

### 3.4 适配层模式（当 HAL 版本与驱动版本不匹配时）

```
┌──────────────────────┐      ┌────────────────┐      ┌─────────────────┐
│ stm32f1xx-hal 0.10.0 │      │  I2cBus 适配器  │      │ ssd1306 0.9+    │
│ 实现 e-h 0.2  trait  │ ───→ │ write/read →    │ ───→ │ 需要 e-h 1.0    │
│ (Write / Read)       │      │ transaction     │      │ (I2c trait)     │
└──────────────────────┘      └────────────────┘      └─────────────────┘
```

遇到版本不匹配时，写一个 ~15 行的 newtype 适配器是 Rust 嵌入式生态的**标准做法**。

---

## 4. stm32f1xx-hal 0.10.0 → 0.11.0 API 变化速查

| 操作 | 0.10.0 写法 | 0.11.0 写法 |
|------|------------|------------|
| 时钟冻结 | `rcc.cfgr.freeze(&mut flash.acr)` | `rcc.freeze(Config::default(), &mut flash.acr)` |
| AFIO 约束 | `dp.AFIO.constrain()` | `dp.AFIO.constrain(&mut dp.RCC)` |
| GPIO 拆分 | `dp.GPIOB.split()` | `dp.GPIOB.split(&mut dp.RCC)` |
| I2C 构造 | `I2c::i2c1(dp.I2C1, (scl, sda), &mut afio.mapr, mode, clocks)` | `I2c::new(dp.I2C1, (scl, sda), mode, &mut rcc)` |
| Clocks 访问 | `clocks.sysclk()` | `rcc.clocks.sysclk()`（字段私有，用方法） |
| `rt` feature | 需要 | **不需要**（cortex-m-rt 自己处理） |

### ⚠️ GPIO/AFIO 必须在 RCC freeze 之前初始化

```rust
// ✅ 正确顺序
let _afio = dp.AFIO.constrain(&mut dp.RCC);     // 先：借 dp.RCC
let mut gpiob = dp.GPIOB.split(&mut dp.RCC);     // 先：借 dp.RCC
let scl = gpiob.pb6.into_alternate_open_drain(...);
let sda = gpiob.pb7.into_alternate_open_drain(...);
// 借用到此结束 ↓
let mut rcc = dp.RCC.freeze(Config::default(), ...); // 后：消费 dp.RCC

// ❌ 错误顺序（dp.RCC 已经被 freeze 消费）
let mut rcc = dp.RCC.freeze(...);
let mut gpiob = dp.GPIOB.split(&mut dp.RCC);  // dp.RCC 已不存在！
```

---

## 5. 关键 Docs.rs 参考

| 文档 | 链接 | 用途 |
|------|------|------|
| **stm32f1xx-hal** | [docs.rs/stm32f1xx-hal/0.11.0](https://docs.rs/stm32f1xx-hal/0.11.0/) | I2c、Mode、DutyCycle、GPIO、RCC API |
| **stm32f1xx-hal I2C 模块** | [i2c 模块文档](https://docs.rs/stm32f1xx-hal/0.11.0/stm32f1xx_hal/i2c/index.html) | `I2c::new()`、`Mode::fast()`、`Instance` trait |
| **ssd1306** | [docs.rs/ssd1306/0.10.0](https://docs.rs/ssd1306/0.10.0/) | `Ssd1306`、`I2CDisplayInterface`、`DisplaySize128x64` |
| **embedded-graphics** | [docs.rs/embedded-graphics/0.8.2](https://docs.rs/embedded-graphics/0.8.2/) | `Text`、`MonoTextStyle`、`Point`、字体（FONT_6X10 等） |
| **embedded-hal** | [docs.rs/embedded-hal/1.0.0](https://docs.rs/embedded-hal/1.0.0/) | `I2c` trait 定义、`Operation`、`ErrorType` |

### 速查常用 API

```rust
// I2C 模式
Mode::standard(100.kHz())                          // 标准模式 100kHz
Mode::fast(400.kHz(), DutyCycle::Ratio2to1)        // 快速模式 400kHz

// 字体
&FONT_4X6       // 4×6 像素（超小）
&FONT_6X10      // 6×10 像素（小，推荐用于 OLED）
&FONT_7X13_BOLD // 7×13 粗体
&FONT_10X20     // 10×20 像素（大标题）

// 文字对齐
Baseline::Top       // 顶部对齐
Baseline::Middle    // 居中
Baseline::Bottom    // 底部对齐
```

---

## 6. 项目文件修改清单

| 文件 | 修改内容 | 原因 |
|------|---------|------|
| `Cargo.toml` | ① `stm32f1xx-hal` 0.10.0→0.11.0（去 `rt` feature）；② 新增 `ssd1306` + `embedded-graphics` | 支持 e-h 1.0 + OLED 驱动 |
| `src/main.rs` | 从 LED 闪烁 → I2C + SSD1306 OLED 显示 "Hello World!" | 实现 OLED 显示功能 |
| `docs/OLED_I2C_GUIDE.md` | **新建**，本文档 | 记录改造过程和技术要点 |
| 其他文件 | 不变 | — |

---

## 7. 踩坑记录

### 坑 1：stm32f1xx-hal 0.10.0 不支持 embedded-hal 1.0

- **现象**：`the trait embedded_hal::i2c::I2c is not implemented for I2c<I2C1, ...>`
- **原因**：0.10.0 的 `BlockingI2c` 只实现了 e-h 0.2 的 `Write`/`Read` trait
- **解决**：升级到 0.11.0（原生支持 e-h 1.0）

### 坑 2：GPIO/AFIO 必须在 RCC freeze 之前初始化

- **现象**：0.11.0 中 `split()` 和 `constrain()` 需要 `&mut dp.RCC`
- **原因**：0.11.0 重构了 RCC 管理，GPIO/AFIO 需要 RCC 引用来配置时钟
- **解决**：先调 `split()`/`constrain()`（借用），再调 `freeze()`（消费）

### 坑 3：Config::default() 使用 HSI 8MHz

- **默认配置**：`Config::default()` 使用内部 HSI 振荡器 8MHz，能满足 I2C 400kHz 需求
- **如果需要更高性能**：用 `Config::hse(8.MHz())` 切换到外部晶振

---

## 8. 快速开始

```bash
# 编译
cargo build

# 烧录并运行
cargo rb led

# Release 模式
cargo rrb led
```

预期效果：OLED 屏幕中央显示 **"Hello World!"**。
