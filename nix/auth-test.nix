{ self, pkgs }:
pkgs.testers.runNixOSTest {
  name = "ses-entry";
  nodes.machine =
    { pkgs, ... }:
    let
      sway = pkgs.writeText "ses-vm-sway" ''
        xwayland disable
        output * bg #235959 solid_color
        bindsym F8 exec ses-lock --ready > "$HOME/ready"
        bindsym F9 exec touch "$HOME/desktop-key"
        bindsym F10 exit
        exec touch "$HOME/started"
      '';
      start = pkgs.writeShellScript "ses-test-session" ''
        export WLR_RENDERER=pixman
        exec ${pkgs.sway-unwrapped}/bin/sway --unsupported-gpu -c ${sway}
      '';
    in
    {
      imports = [ self.nixosModules.default ];
      virtualisation.memorySize = 1536;
      virtualisation.graphics = true;
      virtualisation.qemu.options = [
        "-vga none"
        "-device virtio-vga"
      ];
      hardware.graphics.enable = true;
      environment.sessionVariables.WLR_RENDERER = "pixman";
      environment.systemPackages = [ pkgs.swaybg ];
      users.users.alice.isNormalUser = true;
      users.users.bob.isNormalUser = true;
      programs.ses.lock.enable = true;
      environment.etc."xdg/ses/config.toml".text = "version = 2\nauthentication.input.timeout = 5\n";
      services.ses.greeter = {
        enable = true;
        defaultSession = "sway";
        sessions.sway = [ (toString start) ];
        rememberSession = true;
      };
    };
  testScript = ''
    import secrets
    import time
    from pathlib import Path

    def snapshot(name):
        machine.screenshot(name)
        return (Path(machine.out_dir) / (name + ".png")).read_bytes()


    machine.start()
    machine.wait_for_unit("greetd.service")
    # Per-boot test data. The derivation contains no usable credential.
    def fresh():
        return "".join(secrets.choice("abcdefghijkmnpqrstuvwxyz") for _ in range(12))

    def enter(text):
        for char in text:
            machine.send_key(char, log=False)
        machine.send_key("ret")
        time.sleep(0.65)

    def greeter():
        machine.wait_until_succeeds("pgrep -u greeter -x ses-greeter", timeout=40)
        time.sleep(2)

    def profile(name):
        print("entry metrics",name,machine.succeed("p=$(pgrep -xo " + name + "); grep -E 'VmRSS|Threads' /proc/$p/status; grep ^Pss: /proc/$p/smaps_rollup; ls /proc/$p/fd | wc -l"))

    def set_account(user):
        rc, value = machine.execute(
            "umask 077; secret=$(od -An -N12 -tx1 /dev/urandom | tr -d ' '); "
            + "printf '%s:%s\\n' " + user + ' "$secret" | chpasswd; printf %s "$secret"'
        )
        assert rc == 0 and len(value.strip()) == 24
        return value.strip()

    a, b = set_account("alice"), set_account("bob")
    greeter()
    clock = snapshot("login-clock")
    assert len(clock) > 1000
    machine.succeed("ses-greeter --config /etc/ses/greeter.toml --check")
    profile("ses-greeter")
    start = time.monotonic()
    machine.send_key("tab")
    while snapshot("username") == clock:
        assert time.monotonic() - start < 4
    print("Tab to changed guest screenshot, upper bound ms", round((time.monotonic()-start)*1000,1))
    machine.send_key("f2")
    machine.send_key("ret")
    enter("alice")
    machine.screenshot("login-prompt")
    enter(fresh())
    time.sleep(4)
    machine.screenshot("login-failed")
    machine.fail("test -e /var/lib/ses-greeter/last")
    machine.fail("pgrep -x sway")
    enter(a)
    machine.wait_for_file("/home/alice/started",timeout=25)
    machine.succeed("grep -qx alice /var/lib/ses-greeter/last")
    machine.send_key("f8")
    machine.wait_until_succeeds("grep -q locked /home/alice/ready",timeout=20)
    time.sleep(1)
    machine.screenshot("locked")
    for char in fresh()[:5]:
        machine.send_key(char, log=False)
    time.sleep(.4)
    masked = snapshot("masked")
    assert len(masked) > 1000
    time.sleep(5.6)
    assert snapshot("cleared") != masked
    machine.succeed("pgrep -x ses-lock")
    machine.send_key("esc")
    time.sleep(.5)
    profile("ses-lock")
    enter(fresh())
    time.sleep(4)
    machine.screenshot("lock-failed")
    machine.succeed("pgrep -x ses-lock")
    machine.send_key("f9")
    machine.fail("test -e /home/alice/desktop-key")
    enter(a)
    machine.wait_until_fails("pgrep -x ses-lock",timeout=15)
    machine.send_key("f9")
    machine.wait_for_file("/home/alice/desktop-key",timeout=10)
    machine.send_key("f10")
    greeter()
    machine.succeed("rm /home/alice/started")
    enter(a)
    machine.wait_for_file("/home/alice/started",timeout=20)
    machine.send_key("f10")
    greeter()
    machine.send_key("esc")
    enter("bob")
    enter(b)
    machine.wait_for_file("/home/bob/started",timeout=25)
    machine.succeed("grep -qx bob /var/lib/ses-greeter/last")
    machine.send_key("f8")
    machine.wait_until_succeeds("grep -q locked /home/bob/ready",timeout=20)
    machine.succeed("pkill -KILL -u bob -x ses-lock")
    machine.send_key("f9")
    time.sleep(1)
    machine.fail("test -e /home/bob/desktop-key")
    machine.screenshot("crash-covered")
  '';
}
