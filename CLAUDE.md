# OLED 项目 — STM32F103C8T6 + Embassy 异步运行时

> 基于 Embassy 异步框架的 STM32F103C8T6 SSD1306 OLED 显示项目，支持多任务并发。

## 硬件信息

| 项目 | 详情 |
|---|---|
| 芯片 | STM32F103C8T6 |
| 内核 | Cortex-M3（ARMv7-M） |
| Flash | 64KB @ 0x08000000 |
| RAM | 20KB @ 0x20000000 |
| 调试器 | ST-Link（probe-rs） |

## 项目结构

```
oled/
├── .cargo/
│   └── config.toml      # 编译目标 + probe-rs 配置
├── src/
│   ├── lib.rs           # 库入口（panic handler + defmt logger）
│   ├── main.rs          # 主程序（Embassy 双任务：OLED + LED）
│   └── bin/             # 旧示例程序（已禁用，依赖旧版 HAL）
├── tests/
│   └── integration.rs   # 集成测试
├── docs/
│   └── OLED_I2C_GUIDE.md # I2C 改造指南
├── Cargo.toml
└── CLAUDE.md            # 本文件
```

> ⚠️ `memory.x` 已删除，由 `embassy-stm32` 的 `memory-x` feature 自动生成。

## 依赖一览

| Crate | 版本 | 用途 |
|---|---|---|
| `embassy-executor` | 0.10.0 | 异步任务调度器（线程模式） |
| `embassy-stm32` | 0.6.0 | STM32F1 HAL（Embassy 生态，支持 e-h 1.0） |
| `embassy-time` | 0.5.1 | 异步 Timer（`Timer::after_millis().await`） |
| `cortex-m` | 0.7 | Cortex-M 核心外设抽象 |
| `cortex-m-rt` | 0.7 | 启动代码 + 中断向量表 |
| `defmt` | 1.1 | 嵌入式日志框架 |
| `defmt-rtt` | 1.0 | RTT（Real-Time Transfer）日志传输 |
| `panic-probe` | 1.0 | panic 时通过 probe 输出信息 |
| `ssd1306` | 0.10.0 | SSD1306 OLED 驱动（I2C 模式） |
| `embedded-graphics` | 0.8.2 | 2D 图形库（字体、绘制） |

### embassy-stm32 features

```toml
embassy-stm32 = { version = "0.6.0", features = ["defmt", "stm32f103c8", "time-driver-any", "memory-x"] }
```

| Feature | 含义 |
|---|---|
| `stm32f103c8` | 指定芯片型号，自动配置 Flash/RAM 布局 |
| `memory-x` | 自动生成 `memory.x`（不需手写） |
| `time-driver-any` | 用任意定时器做时间基准 |
| `defmt` | 集成 defmt 日志 |

## 编译配置

- **编译目标**：`thumbv7m-none-eabi`（Cortex-M3，无硬件浮点）
- **链接脚本**：`link.x`（cortex-m-rt 提供）+ `defmt.x`（defmt-rtt 提供）+ embassy-stm32 自动生成的 `memory.x`
- **调试芯片名**：`STM32F103C8`（probe-rs 烧录用）
- **优化**：`opt-level = "s"` + `lto = true`（Embassy 依赖大量泛型，LTO 对瘦身非常重要）

> ⚠️ 不再使用 `flip-link`，Embassy 的异步模型天然避免了栈溢出问题。

## OLED 开发

- **OLED 型号**：SSD1306，128×64 像素，I2C 接口
- **接线**：GND→GND, VCC→3.3V, SCL→PB6, SDA→PB7
- **I2C 配置**：I2C1，阻塞模式（Blocking），兼容 `ssd1306` 同步驱动
- **并发模型**：Embassy 异步运行时，两个 task 并行：
  - `blink_task`：PC13 LED 500ms 闪烁（独立运行，不会被 I2C 阻塞）
  - `main` 循环：OLED 每 2 秒交替显示 "Hello World!" / "Embassy Async!"
- **详细指南**：见 `docs/OLED_I2C_GUIDE.md`

### Embassy vs 裸机对比

| 维度 | 裸机（旧） | Embassy（新） |
|------|----------|-------------|
| 入口宏 | `#[cortex_m_rt::entry]` | `#[embassy_executor::main]` |
| 外设获取 | `pac::Peripherals::take()` + split/freeze | `embassy_stm32::init(Default::default())` |
| 延时 | `cortex_m::asm::delay()` 忙等 | `Timer::after_millis().await` 异步 |
| 多任务 | 顺序执行，无法并发 | 真正的并发，`spawner.spawn()` |
| I2C 构造 | `I2c::new(p.I2C1, (scl, sda), mode, &mut rcc)` | `I2c::new_blocking(p.I2C1, p.PB6, p.PB7, Config::default())` |

## 常用命令

```bash
# 编译
cargo build

# 烧录并运行
cargo rb led

# Release 模式烧录
cargo rrb led
```

## 修改记录

### 2026-07-17 — Embassy 异步迁移

| 文件 | 修改内容 |
|---|---|
| `Cargo.toml` | ① `stm32f1xx-hal` + `semihosting` → `embassy-stm32` + `embassy-executor` + `embassy-time`；② 新增 `autobins = false` |
| `src/main.rs` | 从裸机 I2C → Embassy 异步双任务（OLED 动态显示 + PC13 LED 闪烁） |
| `src/lib.rs` | 移除 `stm32f1xx-hal` 和 `semihosting` 依赖，改用 `cortex_m::asm::udf()` |
| `.cargo/config.toml` | ① 去 `flip-link`；② chip 名改为 `STM32F103C8`；③ 新增 `DEFMT_LOG = "info"` + profile 优化 |
| `memory.x` | **删除**（embassy-stm32 自动生成） |
| `CLAUDE.md` | 更新依赖表、架构说明、Embassy vs 裸机对比 |

### 2026-07-17 — OLED 显示 + HAL 升级

| 文件 | 修改内容 |
|---|---|
| `Cargo.toml` | ① `stm32f1xx-hal` 0.10.0→**0.11.0**（去 `rt` feature）；② 新增 `ssd1306` + `embedded-graphics` |
| `src/main.rs` | 从 LED 闪烁 → I2C + SSD1306 OLED 显示 "Hello World!" |
| `docs/OLED_I2C_GUIDE.md` | **新建**，记录改造全过程、Rust vs C 对比、API 变化、踩坑 |

### 2026-07-14 — 项目初始化，适配 STM32F103C8T6

| 文件 | 修改内容 |
|---|---|
| `.cargo/config.toml` | ① target 改为 `thumbv7m-none-eabi`（Cortex-M3）；② runner chip 改为 `STM32F103C8T6` |
| `Cargo.toml` | 新增 `stm32f1xx-hal = { version = "0.10.0", features = ["stm32f103", "rt", "medium"] }` |
| `memory.x` | **新建**，设置 Flash 64KB @ 0x08000000，RAM 20KB @ 0x20000000 |

## 下一步计划

- [x] 实现 LED 闪烁（PC13 板载 LED）
- [x] OLED 显示 "Hello World!"（I2C + SSD1306）
- [x] Embassy 异步迁移（OLED + LED 并发）
- [ ] 添加串口（USART1）调试输出
- [ ] 添加按键中断控制显示切换
- [ ] 集成传感器（温湿度等）实时显示
