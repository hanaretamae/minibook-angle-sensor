# angle-sensor を systemd サービスとして動かす NixOS モジュール
self:
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.services.minibook-angle-sensor;
  inherit (lib) mkOption types;

  optArg =
    name: value:
    lib.optionals (value != null) [
      name
      (toString value)
    ];

  args = [
    "--interval"
    (toString cfg.interval)
    "--threshold"
    (toString cfg.threshold)
    "--hysteresis"
    (toString cfg.hysteresis)
    "--tilt-threshold"
    (toString cfg.tiltThreshold)
    "--jerk-threshold"
    (toString cfg.jerkThreshold)
    "--lid-switch"
    cfg.lidSwitch
  ]
  ++ optArg "--display-accel" cfg.displayAccel
  ++ optArg "--display-transform" cfg.displayTransform
  ++ optArg "--base-accel" cfg.baseAccel
  ++ optArg "--base-transform" cfg.baseTransform
  ++ ltsmArgs
  ++ cfg.extraArgs;

  configfs = cfg.backend == "configfs";

  # ファームウェアの LTSM の呼び方
  ltsmArgs =
    if configfs then
      [
        "--ltsm-configfs"
        cfg.configfsDir
      ]
    else
      [
        "--tablet-mode-file"
        cfg.tabletModeFile
      ];

  # sysfs の属性 (root のみ書き込み可) をサービスのグループに開ける。
  # 属性はカーネルモジュールが作るので、tmpfiles ではなく起動のたびに設定する。
  grantTabletModeFile = pkgs.writeShellScript "angle-sensor-grant" ''
    ${pkgs.coreutils}/bin/chgrp ${cfg.user} ${lib.escapeShellArg cfg.tabletModeFile}
    ${pkgs.coreutils}/bin/chmod 0220 ${lib.escapeShellArg cfg.tabletModeFile}
  '';
in
{
  options.services.minibook-angle-sensor = {
    enable = lib.mkEnableOption "Chuwi MiniBook X のヒンジ角によるタブレットモード判定";

    package = mkOption {
      type = types.package;
      default = self.packages.${pkgs.stdenv.hostPlatform.system}.default;
      defaultText = lib.literalExpression "minibook-angle-sensor.packages.\${system}.default";
      description = "使う angle-sensor のパッケージ。";
    };

    backend = mkOption {
      type = types.enum [
        "configfs"
        "sysfs"
      ];
      default = "configfs";
      description = ''
        ファームウェアの ACPI メソッド LTSM の呼び方。
        - configfs: カーネル同梱の acpi_configfs で LTSM を呼ぶ SSDT を読み込む。
          外部のカーネルモジュールは要らないが、サービスは configfs に書くため
          CAP_DAC_OVERRIDE を持つ (lockdown が有効だと使えない)。
        - sysfs: chuwi-ltsm-hack モジュールの属性 (tabletModeFile) に書く。
          モジュールは別に用意する。
      '';
    };

    configfsDir = mkOption {
      type = types.str;
      default = "/sys/kernel/config/acpi/table";
      description = "backend = configfs で使う acpi_configfs のディレクトリ。";
    };

    tabletModeFile = mkOption {
      type = types.str;
      default = "/sys/bus/acpi/devices/MDA6655:00/chuwi_ltsm_hack";
      description = "backend = sysfs で 1 (タブレット) か 0 を書く sysfs のファイル。";
    };

    displayAccel = mkOption {
      type = types.nullOr types.str;
      default = null;
      description = "画面側の加速度計。null なら udev の ACCEL_LOCATION=display で探す。";
    };

    baseAccel = mkOption {
      type = types.nullOr types.str;
      default = null;
      description = "本体側の加速度計。null なら udev の ACCEL_LOCATION=base で探す。";
    };

    displayTransform = mkOption {
      type = types.nullOr types.str;
      default = null;
      example = "1,0,0;0,1,0;0,0,1";
      description = "画面側に掛ける行列。null なら udev の ACCEL_MOUNT_MATRIX を使う。";
    };

    baseTransform = mkOption {
      type = types.nullOr types.str;
      default = null;
      example = "1,0,0;0,1,0;0,0,1";
      description = "本体側に掛ける行列。null なら udev の ACCEL_MOUNT_MATRIX を使う。";
    };

    lidSwitch = mkOption {
      type = types.str;
      default = "/proc/acpi/button/lid/LID0";
      description = "蓋スイッチの procfs のディレクトリ。";
    };

    interval = mkOption {
      type = types.addCheck types.number (x: x > 0 && x <= 3600) // {
        description = "0 より大きく 3600 以下の数";
      };
      default = 0.5;
      description = "計測の間隔 (秒)。";
    };

    threshold = mkOption {
      type = types.number;
      default = 45;
      description = "タブレットモードに入るヒンジ角 (度)。";
    };

    hysteresis = mkOption {
      type = types.number;
      default = 20;
      description = "タブレットモードから出るときのヒステリシス (度)。";
    };

    tiltThreshold = mkOption {
      type = types.number;
      default = 20;
      description = "本体が水平からこれ以上傾くと判定を止める角度 (度)。";
    };

    jerkThreshold = mkOption {
      type = types.number;
      default = 6;
      description = "加速度の変化率がこれを超えると判定を止める (m/s^3)。";
    };

    extraArgs = mkOption {
      type = types.listOf types.str;
      default = [ ];
      description = "angle-sensor に追加で渡す引数。";
    };

    user = mkOption {
      type = types.str;
      default = "angle-sensor";
      description = "サービスを動かすユーザーとグループの名前。";
    };
  };

  config = lib.mkIf cfg.enable {
    users.users.${cfg.user} = {
      isSystemUser = true;
      group = cfg.user;
    };
    users.groups.${cfg.user} = { };

    boot.kernelModules = lib.optional configfs "acpi_configfs";

    systemd.services.minibook-angle-sensor = {
      description = "Chuwi MiniBook X hinge-angle / tablet-mode detection";
      # 起動時と nixos-rebuild switch で起動する。加速度計の登録時に起動したいときは、
      # ホストの udev ルールで ENV{SYSTEMD_WANTS}="minibook-angle-sensor.service" を付ける
      wantedBy = [ "multi-user.target" ];
      # 起動直後は加速度計の登録が間に合わず失敗することがあるので、再試行をやめない
      startLimitIntervalSec = 0;
      after = [
        "systemd-udev-settle.service"
      ]
      ++ lib.optionals configfs [
        "systemd-modules-load.service"
        "sys-kernel-config.mount"
      ];
      requires = lib.optional configfs "sys-kernel-config.mount";
      serviceConfig = {
        ExecStartPre = lib.optional (!configfs) "+${grantTabletModeFile}";
        ExecStart = lib.escapeShellArgs ([ (lib.getExe cfg.package) ] ++ args);
        # 異常終了や SIGKILL でもラップトップモードに戻す (タブレットモードでは
        # ファームウェアがキーボードとタッチパッドを止めているため)。root で実行する。
        ExecStopPost = "-+${
          lib.escapeShellArgs (
            [
              (lib.getExe cfg.package)
              "--reset"
            ]
            ++ ltsmArgs
          )
        }";
        Restart = "on-failure";
        RestartSec = 2;

        User = cfg.user;
        Group = cfg.user;

        # configfs: root 所有の acpi/table に項目を作るため CAP_DAC_OVERRIDE だけを持ち、
        #   書き込めるのは configfsDir だけにする (/sys と /proc/sys は読み取り専用)。
        # sysfs: 属性はグループに開けてあるので特権は持たない。/sys に書くので
        #   ProtectKernelTunables は使わない。
        # どちらも /proc/acpi/button を読むので ProcSubset=pid は使わない。
        AmbientCapabilities = lib.optional configfs "CAP_DAC_OVERRIDE";
        CapabilityBoundingSet = if configfs then "CAP_DAC_OVERRIDE" else "";
        ProtectKernelTunables = configfs;
        ReadWritePaths = lib.optional configfs cfg.configfsDir;
        IPAddressDeny = "any";
        LockPersonality = true;
        MemoryDenyWriteExecute = true;
        NoNewPrivileges = true;
        PrivateDevices = true;
        PrivateNetwork = true;
        PrivateTmp = true;
        ProtectClock = true;
        ProtectControlGroups = true;
        ProtectHome = true;
        ProtectHostname = true;
        ProtectKernelLogs = true;
        ProtectKernelModules = true;
        ProtectProc = "invisible";
        ProtectSystem = "strict";
        RemoveIPC = true;
        RestrictAddressFamilies = "none";
        RestrictNamespaces = true;
        RestrictRealtime = true;
        RestrictSUIDSGID = true;
        SystemCallArchitectures = "native";
        SystemCallFilter = [
          "@system-service"
          "~@privileged"
          "~@resources"
        ];
        UMask = "0077";
      };
    };
  };
}
