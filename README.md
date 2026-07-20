# 电机控制 — STM32F103C8T6 + Emm_V5

> Rust 移植 Emm_V5 闭环步进电机 BSP 驱动，通过串口实现 PC 端电机控制。

## 硬件

| 组件 | 型号 |
|------|------|
| MCU | STM32F103C8T6（Cortex-M3） |
| 电机驱动 | Emm_V5.0 闭环步进（ZDT_X42S） |
| 调试器 | ST-Link V2 |

## 快速开始

```bash
# 安装编译目标
rustup target add thumbv7m-none-eabi

# 编译
cargo build

# 烧录 + 运行
cargo rb dianji
```

## 串口命令

通过 UART2（PA2/PA3，115200 8N1）发送命令：

```
1<圈数>   → 正转 N 圈    （例：110 = 正转 10 圈）
2<圈数>   → 反转 N 圈    （例：25 = 反转 5 圈）
```

电机收到命令后通过 UART1（PA9/PA10）发送 Emm 协议帧控制电机。

## 项目结构

```
src/
├── main.rs        # 主程序：双串口 + 命令处理主循环
├── motor.rs       # Emm_V5 驱动库（30+ API）
├── command.rs     # 命令解析器
└── lib.rs         # panic handler + logger
```

## 技术栈

- **异步运行时**：Embassy（协程 + 多任务并发）
- **日志**：defmt + RTT
- **烧录**：probe-rs
- **电机协议**：Emm_V5.0 帧格式（115200 8N1，固定校验 0x6B）

## 许可

MIT OR Apache-2.0
