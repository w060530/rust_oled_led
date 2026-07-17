# OLED 项目 — STM32F103C8T6

> 基于 `app-template`（cortex-m-quickstart）的 Rust 嵌入式项目，目标芯片为 STM32F103C8T6（Cortex-M3）。现已改为 SSD1306 OLED 显示屏项目。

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
led/
├── .cargo/
│   └── config.toml      # 编译目标 + probe-rs 配置
├── src/
│   ├── lib.rs           # 库入口（panic handler + HAL 导入）
│   └── bin/             # 示例程序
│       ├── hello.rs
│       ├── bitfield.rs
│       ├── format.rs
│       ├── levels.rs
│       ├── overflow.rs
│       └── panic.rs
├── tests/
│   └── integration.rs   # 集成测试
├── memory.x             # 内存布局（Flash + RAM 地址和大小）
├── Cargo.toml
└── CLAUDE.md            # 本文件
```

## 依赖一览

| Crate | 版本 | 用途 |
|---|---|---|
| `cortex-m` | 0.7 | Cortex-M 核心外设抽象 |
| `cortex-m-rt` | 0.7 | 启动代码 + 中断向量表 |
| `defmt` | 1.1 | 嵌入式日志框架 |
| `defmt-rtt` | 1.0 | RTT（Real-Time Transfer）日志传输 |
| `panic-probe` | 1.0 | panic 时通过 probe 输出信息 |
| `semihosting` | 0.1 | 通过调试器退出程序 |
| `stm32f1xx-hal` | **0.11.0** | STM32F1 系列 HAL（支持 embedded-hal 1.0） |
| `ssd1306` | 0.10.0 | SSD1306 OLED 驱动（I2C 模式） |
| `embedded-graphics` | 0.8.2 | 2D 图形库（字体、绘制） |

### stm32f1xx-hal features

```toml
stm32f1xx-hal = { version = "0.11.0", features = ["stm32f103", "medium"] }
```

| Feature | 含义 |
|---|---|
| `stm32f103` | 指定芯片型号为 STM32F103 |
| `medium` | 中等密度芯片（Flash 64KB，F103C8T6 属于此类） |

> ⚠️ 0.11.0 移除了 `rt` feature，cortex-m-rt 自己处理中断向量表。

## 编译配置

- **编译目标**：`thumbv7m-none-eabi`（Cortex-M3，无硬件浮点）
- **linker**：`flip-link`（防止栈溢出）
- **链接脚本**：`link.x`（cortex-m-rt 提供）+ `defmt.x`（defmt-rtt 提供）
- **调试芯片名**：`STM32F103C8T6`（probe-rs 烧录用）

## OLED 开发

- **OLED 型号**：SSD1306，128×64 像素，I2C 接口
- **接线**：GND→GND, VCC→3.3V, SCL→PB6, SDA→PB7
- **I2C 配置**：I2C1, Fast Mode 400kHz
- **详细指南**：见 `docs/OLED_I2C_GUIDE.md`

## 常用命令

```bash
# 编译
cargo build

# 烧录并运行
cargo rb led

# Release 模式烧录
cargo rrb led

# 运行单元测试（在目标硬件上）
cargo test --lib

# 运行集成测试
cargo test --test integration
```

## 修改记录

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
- [ ] 添加串口（USART1）调试输出
- [ ] 集成定时器中断

## 踩坑记录

（暂无）
