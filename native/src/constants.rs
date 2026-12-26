pub const APP_NAME: &str = "校园网自动重连";
pub const APP_ID: &str = "CampusReconnect";
pub const APP_VERSION: &str = "2.0.0-native";
pub const MUTEX_NAME: &str = "Local\\CampusReconnect_SingleInstance_Mutex";
pub const WAKE_EVENT_NAME: &str = "Local\\CampusReconnect_ShowWindow_Event";

pub const DEFAULT_PORTAL_URL: &str = "";
pub const DEFAULT_AC_ID: &str = "1";
pub const DEFAULT_PRIMARY_WIFI: &str = "";

pub const ISP_OPTIONS: &[(&str, &str)] = &[
    ("无后缀 (纯账号)", ""),
    ("自定义后缀", "__custom__"),
];

pub const CONNECTIVITY_PROBES: &[(&str, u16, &str, u16, &str)] = &[
    // (host, port, path, expected_status, expected_substr)
    ("connect.rom.miui.com", 80, "/generate_204", 204, ""),
    ("www.msftconnecttest.com", 80, "/connecttest.txt", 200, "Microsoft Connect Test"),
    ("captive.apple.com", 80, "/hotspot-detect.html", 200, "Success"),
];

pub const EVENT_CATEGORIES: &[(&str, &[&str])] = &[
    ("全部记录", &[]),
    (
        "休眠与唤醒",
        &[
            "system_suspend",
            "system_wake",
            "system_shutdown",
            "session_unlock",
            "session_logon",
        ],
    ),
    ("重连成功", &["auth_success", "online", "wifi_connect", "wifi_radio_on"]),
    (
        "断网与失败",
        &["disconnect", "wifi_bounce", "wifi_fail", "auth_fail", "auth_pause", "error"],
    ),
    (
        "手动与设置",
        &[
            "manual_reconnect",
            "manual_logout",
            "settings_saved",
            "autostart_update",
            "wifi_skip",
        ],
    ),
];

pub fn event_label(ev: &str) -> &'static str {
    match ev {
        "app_start" => "程序启动",
        "app_stop" => "程序退出",
        "system_suspend" => "系统休眠",
        "system_wake" => "系统唤醒",
        "system_shutdown" => "关机/重启",
        "session_unlock" => "屏幕解锁",
        "session_logon" => "用户登录",
        "disconnect" => "检测到断网",
        "online" => "恢复联网",
        "wifi_connect" => "Wi-Fi连接",
        "wifi_radio_on" => "开启Wi-Fi",
        "wifi_bounce" => "Wi-Fi刷新",
        "wifi_fail" => "Wi-Fi失败",
        "wifi_skip" => "Wi-Fi跳过",
        "auth_success" => "认证成功",
        "auth_fail" => "认证失败",
        "auth_pause" => "自动暂停",
        "manual_reconnect" => "手动重连",
        "manual_logout" => "手动注销",
        "settings_saved" => "保存设置",
        "autostart_update" => "自启设置",
        "error" => "运行异常",
        _ => "其他事件",
    }
}

pub fn is_fatal_auth_error(code: &str) -> bool {
    // Only pause permanently for errors that strictly require user action (wrong creds / disabled / arrears).
    // Transient kick/ghost-session errors (e.g. E2620 right after being kicked) should NOT disable auto-reconnect!
    matches!(
        code,
        "E2531"
            | "E2533"
            | "E2534"
            | "E2535"
            | "E2536"
            | "E2553"
            | "E2606"
            | "E2607"
            | "E2616"
            | "E6501"
            | "E6506"
            | "E6508"
            | "E6510"
            | "E6516"
            | "E6517"
            | "E6520"
            | "E3001"
            | "E3004"
            | "user_must_modify_password"
    )
}

pub fn translate_srun_code(code: &str) -> Option<&'static str> {
    Some(match code {
        "E0000" => "登录成功",
        "E2531" => "用户不存在",
        "E2532" => "两次认证间隔太短，请稍候10秒后再重试",
        "E2533" => "密码错误次数超过限制，请5分钟后再重试",
        "E2534" => "存在代理行为，账号被暂时禁用",
        "E2535" => "认证系统已经被禁用",
        "E2536" => "授权已过期",
        "E2553" => "账号或密码错误",
        "E2554" => "EAP 校验失败",
        "E2555" => "未绑定运营商账号",
        "E2601" => "客户端类型不匹配",
        "E2602" => "未绑定手机号或绑定了非联通手机号码",
        "E2606" => "用户被禁用",
        "E2607" => "产品被禁用",
        "E2611" => "当前设备非该账号绑定设备",
        "E2612" => "MAC 地址在黑名单中",
        "E2613" => "NAS PORT 绑定错误",
        "E2614" => "MAC 地址绑定错误",
        "E2615" => "IP 地址绑定错误",
        "E2616" => "用户已欠费",
        "E2617" => "消费额度已满",
        "E2620" => "在线设备数量已达上限，请先注销其他设备",
        "E2621" => "已达到授权人数上限",
        "E2806" => "找不到符合条件的产品",
        "E2807" => "找不到符合条件的计费策略",
        "E2808" => "找不到符合条件的控制策略",
        "E2833" => "IP 不在 DHCP 表中，需要重新获取地址",
        "E2840" => "校内地址不允许访问外网",
        "E2841" => "IP 地址绑定错误",
        "E2842" => "该 IP 无需认证可直接上网",
        "E2843" => "IP 地址不在 IP 表中",
        "E2844" => "IP 地址在黑名单中",
        "E2901" => "第三方认证接口返回错误",
        "E3001" => "流量或时长已用尽",
        "E3004" => "余额不足",
        "E6500" => "认证程序未启动",
        "E6501" => "用户名输入错误",
        "E6502" => "注销失败或没有账号在线",
        "E6503" => "账号不在线上",
        "E6504" => "注销成功，请等待1分钟后重新登录",
        "E6505" => "MAC 地址不正确",
        "E6506" => "用户名或密码错误",
        "E6507" => "无需认证，可直接上网",
        "E6508" => "已欠费，请尽快充值",
        "E6510" => "账号已被删除",
        "E6511" => "IP 已存在，请稍后再试",
        "E6512" => "在线用户已满，请稍后再试",
        "E6513" => "正在注销在线账号，请稍后重连",
        "E6516" => "流量已用尽",
        "E6517" => "时长已用尽",
        "E6518" => "IP 地址不合法",
        "E6519" => "当前时段不允许连接",
        "E6520" => "账号已禁用",
        "E6522" => "客户端时间与服务器偏差过大",
        "E6523" => "认证服务无响应",
        "E6524" => "计费系统尚未授权",
        "E6525" => "后台服务器无响应",
        "E6526" => "本机 IP 已经在线",
        "E6527" => "当前设备不在线",
        "E6528" => "已被服务器强制下线",
        "ip_already_online_error" => "本机 IP 已经在线",
        "not_online_error" => "当前设备不在线",
        "no_response_data_error" => "认证服务器无响应数据",
        "speed_limit_error" => "认证请求太频繁，请等待10秒后重试",
        "challenge_expire_error" => "Challenge 已过期",
        "sign_error" => "签名错误",
        "user_must_modify_password" => "密码较弱或长期未修改，请前往自助服务修改密码",
        "CHALLENGEFailedBASRespondTimeout" => "网络连接超时，请稍后重试",
        "INFOFailedBASRespondTimeout" => "BAS 无响应",
        "TheServerIsNotResponding" => "服务等待超时，请稍后重试",
        "AuthResaultTimeoutErr" => "Portal 服务请求超时",
        "SrunPortalServerError" => "Portal 服务请求错误",
        "MemoryDbError" => "深澜认证服务无响应",
        "NoAcidError" => "网络设备未返回 AC_ID",
        "E2901:(ThirdParty1)bindUser2:LdapBindError" => "账号或密码错误",
        "E2901:(ThirdParty1)ldapFirstEntryError" => "账号或密码错误",
        _ => return None,
    })
}
