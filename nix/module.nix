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
  ++ optArg "--tablet-mode-file" cfg.tabletModeFile
  ++ cfg.extraArgs;

  file = lib.escapeShellArg cfg.tabletModeFile;

  # sysfs の属性 (root のみ書き込み可) をサービスのグループに開ける。
  # 属性はカーネルモジュールが作るので、tmpfiles ではなく起動のたびに設定する。
  grantTabletModeFile = pkgs.writeShellScript "angle-sensor-grant" ''
    ${pkgs.coreutils}/bin/chgrp ${cfg.user} ${file}
    ${pkgs.coreutils}/bin/chmod 0220 ${file}
  '';

  # 異常終了や SIGKILL でもラップトップモードに戻す (タブレットモードでは
  # ファームウェアがキーボードとタッチパッドを止めているため)
  resetTabletMode = pkgs.writeShellScript "angle-sensor-reset" ''
    printf 0 > ${file}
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

    tabletModeFile = mkOption {
      type = types.nullOr types.str;
      default = "/sys/bus/acpi/devices/MDA6655:00/chuwi_ltsm_hack";
      description = ''
        状態 (1 = タブレット、0 = それ以外) を書く sysfs のファイル。
        既定は chuwi-ltsm-hack モジュールの属性。null にすると書かない。
      '';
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
      type = types.numbers.between 0 3600;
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

    # 起動のきっかけ (wantedBy や udev の SYSTEMD_WANTS) はホスト側で決める
    systemd.services.minibook-angle-sensor = {
      description = "Chuwi MiniBook X hinge-angle / tablet-mode detection";
      after = [ "systemd-udev-settle.service" ];
      serviceConfig = {
        ExecStartPre = lib.optional (cfg.tabletModeFile != null) "+${grantTabletModeFile}";
        ExecStart = lib.escapeShellArgs ([ (lib.getExe cfg.package) ] ++ args);
        ExecStopPost = lib.optional (cfg.tabletModeFile != null) "-+${resetTabletMode}";
        Restart = "on-failure";
        RestartSec = 2;

        User = cfg.user;
        Group = cfg.user;

        # hardening
        # sysfs の属性に書くので ProtectKernelTunables は使わない (/sys が読み取り専用になる)。
        # /proc/acpi/button を読むので ProcSubset=pid も使わない。
        CapabilityBoundingSet = "";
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
