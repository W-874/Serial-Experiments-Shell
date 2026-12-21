# 会话与锁屏

`ses open session` 和 `ses open power` 打开同一个菜单。锁定也能从控制中心或 `ses open lock` 单独进入。选中动作后核对文字，再点击确认，或用方向键选择确认项后按 Enter。Esc 返回，离开面板取消尚未提交的确认。请求发给系统后无法用关闭面板撤销。

| 入口 | 系统接口 | 范围 |
|---|---|---|
| 锁定 | `Session.Lock` | 请求会话中的可信锁屏器 |
| 睡眠、休眠 | `Manager.Suspend`、`Manager.Hibernate` | 整机，休眠选项按系统能力显示 |
| 注销 | `Session.Terminate` | 结束当前登录会话，未保存工作可能丢失 |
| 重启、关机 | `Manager.Reboot`、`Manager.PowerOff` | 整机，可能影响其他用户 |

系统接口由 [systemd-logind](https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.login1.html) 提供。SES 查询 `GetSession("auto")`、会话前台与锁定状态和 `Can…` 能力。确认时复查所属连接、当前会话和目标版本。系统可以拒绝或要求认证。SES 不提高权限，不绕过系统阻止条件，不会在总线重连后再次提交。

- `modules.power = false` 关闭会话菜单。独立锁屏入口由 `modules.lock` 控制，可单独禁用。电池、功耗模式与这两项分开。
- `ses get session` 仅返回脱敏状态。CLI 不接受执行注销、关机等动作的指令。`ses quit` 只让本显示上的 SES 退出。
- `--read-only` 拒绝会话操作。`--mock` 不调用 logind，模拟锁定没有安全保护。

## 使用现有锁屏器

**必须有可信锁屏器响应 logind 的 Lock 信号。** D-Bus 请求返回成功只说明已发出请求。SES 等待 3 秒检查 `LockedHint`，未得到确认时提示检查锁屏器。该提示由会话提供，无法独立证明屏幕已经受到保护。没有验证锁屏器之前，不应依靠该入口离开设备。

已有可用的会话锁可继续使用。将来单独运行 SES 时，如果原来的锁屏由 DMS 提供，应先确保有独立的锁屏服务。以下是支持相应协议的合成器使用 [swayidle 的 lock 和 before-sleep 事件](https://github.com/swaywm/swayidle/blob/master/swayidle.1.scd) 的可选 Home Manager 配置。不要和其他会话锁重复启动。

```nix
{ pkgs, ... }:
let
  lock = "${pkgs.swaylock}/bin/swaylock -f";
in
{
  programs.swaylock.enable = true;
  services.swayidle = {
    enable = true;
    events = {
      inherit lock;
      before-sleep = lock;
    };
  };
}
```

参考 [Home Manager 26.11 的 swayidle 模块](https://github.com/nix-community/home-manager/blob/9119e111003c5f7bacaf5c51e554f93d8c32f1f1/modules/services/swayidle.nix)。NixOS 上使用 swaylock 还需要 PAM 支持，例如在系统配置中声明 `security.pam.services.swaylock = {};`，详见 [swaylock 模块说明](https://github.com/nix-community/home-manager/blob/9119e111003c5f7bacaf5c51e554f93d8c32f1f1/modules/programs/swaylock.nix)。SES 模块不会安装或配置这些服务。

## 隔离验证

在 `nix develop .#test` 中构建 `cargo build --locked --examples` 和 `cargo build --locked --release` 后运行 `python3 scripts/phase3/test_session.py`。脚本仅向专用测试总线上的 logind 对端发送六种请求，验证每项确认与取消、锁屏未确认超时、只读、状态变化和权限错误。实机只核对会话状态，不执行锁屏、睡眠、休眠、注销、重启、关机。
