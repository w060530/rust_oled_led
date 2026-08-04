# 电机控制 — STM32F407VG + RS485 多电机总线

> Rust 移植 Emm_V5 闭环步进电机 BSP 驱动，通过 RS485 总线控制 4 台步进电机，PC 端串口命令交互。

## 硬件

| 组件 | 型号 |
|------|------|
| MCU | STM32F407VG（Cortex-M4F） |
| 电机驱动 | Emm_V5.0 闭环步进（ZDT_X42S） ×4 |
| 通信 | RS485 半双工总线（UART4） |
| 调试器 | ST-Link V2 |

## 快速开始

```bash
# 安装编译目标（Cortex-M4F，硬浮点）
rustup target add thumbv7em-none-eabihf

# 编译
cargo build

# 烧录 + 运行
cargo rb dianji
```

## 串口命令

通过 USART1（PA9/PA10，DMA 异步，115200 8N1）发送命令：

```
<电机号><方向><圈数>
```

- 第 1 位 = 电机编号（1~4）
- 第 2 位 = 方向（1 = 正转，2 = 反转）
- 剩余 = 圈数（整数）

| 命令 | 含义 |
|------|------|
| `1110` | 1号电机 正转 10 圈 |
| `225` | 2号电机 反转 5 圈 |
| `31100` | 3号电机 正转 100 圈 |
| `4210` | 4号电机 反转 10 圈 |

响应：`OK\r\n`（成功）或 `ERR:CMD\r\n` / `ERR:UART\r\n`（失败）。

## 项目结构

```
src/
├── main.rs        # 主程序：初始化 + 任务启动
├── init.rs        # F407 外设初始化（USART1 DMA + UART4 RS485）
├── motor.rs       # Emm_V5 驱动库（30+ API，RS485 多电机总线）
├── command.rs     # 串口命令解析器（含单元测试）
├── task.rs        # LED 心跳任务 + 命令执行主循环
└── lib.rs         # panic handler + defmt logger
```

## 硬件接线

### 电机通信 — RS485 总线（UART4）

| STM32F407 | RS485 模块 | 说明 |
|-----------|-----------|------|
| PA0 (TX) | DI | 数据输入 |
| PA1 (RX) | RO | 数据输出 |
| PA2 | DE + RE | 方向控制（高=发送，低=接收） |
| GND | GND | 共地 |

### PC 通信（USART1）

| STM32F407 | USB-TTL |
|-----------|---------|
| PA9 (TX) | RX |
| PA10 (RX) | TX |
| GND | GND |

### 心跳指示

| STM32F407 | 说明 |
|-----------|------|
| PC13 | 板载 LED，500ms 闪烁 |

## 技术栈

- **异步运行时**：Embassy（协程 + 多任务并发）
- **日志**：defmt + RTT
- **烧录**：probe-rs（`--chip STM32F407VG`）
- **电机协议**：Emm_V5.0 帧格式（RS485 半双工，115200 8N1，固定校验 0x6B）
- **编译目标**：`thumbv7em-none-eabihf`（Cortex-M4F + FPU）

## 许可

MIT OR Apache-2.0
