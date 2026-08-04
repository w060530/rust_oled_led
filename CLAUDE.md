# 电机控制项目 — STM32F407VG + Embassy 异步运行时

> Rust 移植 Emm_V5 闭环步进电机 BSP 驱动，通过 RS485 总线控制 4 台电机，PC 端串口命令交互。

## 硬件信息

| 项目 | 详情 |
|---|---|
| 芯片 | STM32F407VG |
| 内核 | Cortex-M4F（ARMv7E-M，硬浮点） |
| Flash | 1MB @ 0x08000000 |
| RAM | 192KB @ 0x20000000 |
| 调试器 | ST-Link（probe-rs） |
| 电机驱动 | Emm_V5.0 闭环步进驱动（ZDT_X42S / Y42 系列）×4 |
| 通信 | RS485 半双工总线 |

## 项目结构

```
dt/
├── .cargo/
│   └── config.toml             # 编译目标 + probe-rs 配置
├── src/
│   ├── lib.rs                  # 库入口（panic handler + defmt logger）
│   ├── main.rs                 # 主程序入口
│   ├── init.rs                 # F407 外设初始化（USART1 DMA + UART4 RS485）
│   ├── motor.rs                # Emm_V5 电机驱动库（30+ API）
│   ├── task.rs                 # LED 心跳任务 + 命令执行主循环
│   └── command.rs              # 串口命令解析器（含单元测试）
├── tests/
│   └── integration.rs          # 集成测试
├── Cargo.toml
├── CLAUDE.md                   # 本文件
└── README.md                   # 项目介绍
```

## 依赖一览

| Crate | 版本 | 用途 |
|---|---|---|
| `embassy-executor` | 0.10.0 | 异步任务调度器（线程模式） |
| `embassy-stm32` | 0.6.0 | STM32F4 HAL（Embassy 生态） |
| `embassy-time` | 0.5.1 | 异步 Timer（`Timer::after_millis().await`） |
| `cortex-m` | 0.7 | Cortex-M 核心外设抽象 |
| `cortex-m-rt` | 0.7 | 启动代码 + 中断向量表 |
| `defmt` | 1.1 | 嵌入式日志框架 |
| `defmt-rtt` | 1.0 | RTT 日志传输 |
| `panic-probe` | 1.0 | panic 时通过 probe 输出信息 |
| `embedded-io` | 0.7 | 嵌入式 I/O trait（`Write` 等） |

### embassy-stm32 features

```toml
embassy-stm32 = { version = "0.6.0", features = ["defmt", "stm32f407vg", "time-driver-any", "memory-x"] }
```

| Feature | 含义 |
|---|---|
| `stm32f407vg` | 指定芯片型号，自动配置 Flash/RAM 布局 |
| `memory-x` | 自动生成 `memory.x`（不需手写） |
| `time-driver-any` | 用任意定时器做时间基准 |
| `defmt` | 集成 defmt 日志 |

## 编译配置

- **编译目标**：`thumbv7em-none-eabihf`（Cortex-M4F，硬浮点）
- **链接脚本**：`link.x` + `defmt.x` + embassy-stm32 自动生成的 `memory.x`
- **调试芯片名**：`STM32F407VG`（probe-rs 烧录用）
- **优化**：`opt-level = "s"` + `lto = true`
- **日志级别**：`DEFMT_LOG = "debug"`

## 硬件接线

### 电机通信 — RS485 总线（UART4）

| STM32F407 | RS485 模块 | 说明 |
|-----------|-----------|------|
| PA0 (TX) | DI | 数据输入 |
| PA1 (RX) | RO | 数据输出 |
| PA2 | DE + RE | 方向控制（高=发送，低=接收） |
| GND | GND | 共地 |

### PC 通信（USART1，DMA 异步）

| STM32F407 | USB-TTL |
|-----------|---------|
| PA9 (TX) | RX |
| PA10 (RX) | TX |
| GND | GND |

> DMA 通道：TX = DMA2_CH7 / Stream7，RX = DMA2_CH5 / Stream5

### 心跳指示

| STM32F407 | 说明 |
|-----------|------|
| PC13 | 板载 LED，500ms 闪烁 |

## 串口控制协议

### 命令格式

```
<电机号1字符><方向1字符><圈数数字>
```

- 第 1 位 = 电机编号（`1`~`4`）
- 第 2 位 = 方向（`1` = 正转，`2` = 反转）
- 剩余 = 圈数（整数）

### 示例

| 命令 | 含义 |
|------|------|
| `1110` | 1号电机 正转 10 圈 |
| `225` | 2号电机 反转 5 圈 |
| `31100` | 3号电机 正转 100 圈 |
| `4210` | 4号电机 反转 10 圈 |

### 响应

| 响应 | 含义 |
|------|------|
| `OK\r\n` | 命令执行成功 |
| `ERR:CMD\r\n` | 命令格式错误 |
| `ERR:UART\r\n` | RS485 通信失败 |

## Emm_V5 驱动架构（motor.rs）

### 通信规格
- **物理层**：RS485 半双工，UART4 阻塞模式，115200 8N1，PA2 控制 DE/RE
- **帧格式**：`地址(1B) + 功能码(1B) + [命令码(1B)] + 数据(N B) + 校验(1B, 0x6B)`
- **电机地址**：1~4（代码中 `MOTORS: [u8; 4] = [1, 2, 3, 4]`）
- **当前模式**：发后即忘（fire-and-forget），不等待电机返回帧

### API 分类（共 30+ 函数）

| 类别 | 函数 | 说明 |
|------|------|------|
| 系统控制 | `en_control` | 电机使能/失能 |
| | `trigger_encoder_cal` | 触发编码器校准 |
| | `reset_cur_pos_to_zero` | 当前位置清零 |
| | `reset_clog_pro` | 清除堵转保护 |
| | `restore_motor` | 恢复出厂设置 |
| 运动控制 | `pos_control` | **位置模式**（最常用） |
| | `vel_control` | 速度模式（持续旋转） |
| | `qpos_control` | 快速位置模式 |
| | `stop_now` | 紧急停止 |
| | `synchronous_motion` | 触发同步运动 |
| 归零 | `origin_set_o` / `origin_trigger_return` / ... | 7 个归零相关函数 |
| 参数读写 | `modify_pid_params` / `modify_micro_step` / ... | 18 个参数读写函数 |
| 系统查询 | `read_sys_params` | 读取电压/电流/位置/速度等 |

### 关键常量

| 常量 | 值 | 说明 |
|------|-----|------|
| `PULSE_PER_REV` | 3200 | 16 细分下每圈脉冲数 |
| `CHECKSUM` | 0x6B | 帧校验字节 |
| `BROADCAST_ADDR` | 0 | 广播地址 |

## 常用命令

```bash
# 编译检查
cargo check

# 编译
cargo build

# 烧录并运行
cargo rb dianji

# Release 模式烧录
cargo rrb dianji
```

## 修改记录

### 2026-07-20 — F407 + RS485 多电机总线迁移

| 文件 | 修改内容 |
|---|---|
| `Cargo.toml` | `stm32f103c8` → `stm32f407vg` |
| `.cargo/config.toml` | ① 编译目标 `thumbv7m-none-eabi` → `thumbv7em-none-eabihf`；② probe-rs chip `STM32F103C8` → `STM32F407VG` |
| `src/main.rs` | ① 启动信息更新为 F407 + RS485；② 引入 `init`、`task` 模块 |
| `src/init.rs` | **新建**，F407 外设初始化（USART1 DMA + UART4 RS485 + PA2 DE 控制） + 4 台电机使能 |
| `src/task.rs` | **新建**，LED 心跳任务 + 命令执行 + 主循环 |
| `src/motor.rs` | UART1 TTL 直连 → UART4 RS485 总线（`MotorBus` 结构体，自动控制 DE 引脚） |
| `src/command.rs` | 命令格式 `1<圈数>` → `<电机号><方向><圈数>`（支持 1~4 号电机） |

### 2026-07-18 — Rust 移植 Emm_V5 BSP 驱动（电机控制迁移，F103 阶段）

| 文件 | 修改内容 |
|---|---|
| `Cargo.toml` | ① `led` → `dianji`；② 移除 `ssd1306` + `embedded-graphics`，新增 `embedded-io` |
| `.cargo/config.toml` | `DEFMT_LOG` 从 `"info"` → `"debug"` |
| `src/main.rs` | 从 OLED 显示 → 双串口电机控制 |
| `src/motor.rs` | **新建**，Emm_V5 完整驱动库（30+ API，类型安全枚举替代 C 魔数） |
| `src/command.rs` | **新建**，串口命令解析器 |

### 2026-07-17 — Embassy 异步迁移（OLED 项目）

| 文件 | 修改内容 |
|---|---|
| `Cargo.toml` | `stm32f1xx-hal` + `semihosting` → `embassy-stm32` + `embassy-executor` + `embassy-time` |
| `src/main.rs` | 从裸机 I2C → Embassy 异步双任务（OLED + LED 闪烁） |

## 下一步计划

- [x] motor.rs：Emm_V5 全部 API 移植
- [x] command.rs：串口命令解析
- [x] main.rs：F407 + RS485 多电机框架
- [x] init.rs：F407 外设初始化 + 4 电机使能
- [x] task.rs：LED 心跳 + 命令执行主循环
- [x] 更新 README.md
- [ ] UART1 接收：读取电机返回帧（位置、速度、电压等），通过 USART1 回传 PC
- [ ] 扩展命令：支持速度模式、归零、参数查询等
- [ ] 硬件联调实测
- [ ] git commit + push
