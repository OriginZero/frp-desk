use cpui::{IconName, Side, Sizing, Tone, Ui};
use frp_core::{AuthMethod, ProcessState, ProxyType, TransportProtocol, generate_frpc_toml};

use crate::app::{ActiveSheet, FrpDeskApp, InstanceTab};
use crate::views::log_level_color;

const INSTANCE_TABS: [(InstanceTab, &str); 5] = [
    (InstanceTab::Basic, "基础"),
    (InstanceTab::Server, "服务器"),
    (InstanceTab::Transport, "传输"),
    (InstanceTab::WebServer, "管理接口"),
    (InstanceTab::Toml, "TOML 预览"),
];

pub fn render(ui: &mut Ui<'_>, app: &mut FrpDeskApp) {
    if matches!(app.sheet, ActiveSheet::None) {
        return;
    }

    let mut close_sheet = false;
    let mut save_instance: Option<(bool, frp_core::InstanceConfig, bool)> = None;
    let mut save_proxy: Option<(String, bool, frp_core::ProxyConfig)> = None;
    let mut clear_log_id: Option<String> = None;

    let (title, desc, width) = match &app.sheet {
        ActiveSheet::InstanceEditor { is_new, draft, .. } => (
            if *is_new {
                "新建 frpc 实例".to_string()
            } else {
                format!("配置实例 · {}", draft.name)
            },
            "配置 frps 服务器连接、传输协议与本地管理接口（参考 frpc-desktop 分页抽屉）"
                .to_string(),
            520,
        ),
        ActiveSheet::ProxyEditor { is_new, draft, .. } => (
            if *is_new {
                "新建隧道".to_string()
            } else {
                format!("编辑隧道 · {}", draft.name)
            },
            "保存后若实例运行中，将自动触发热重载".to_string(),
            460,
        ),
        ActiveSheet::InstanceLogs { instance_name, .. } => (
            format!("实时日志 · {instance_name}"),
            "仅显示当前实例输出，最多保留最近 2,000 行".to_string(),
            560,
        ),
        ActiveSheet::None => return,
    };

    let logs_snapshot = match &app.sheet {
        ActiveSheet::InstanceLogs { instance_id, .. } => app.manager.logs_for(Some(instance_id)),
        _ => Vec::new(),
    };

    ui.sheet("main-sheet")
        .side(Side::Right)
        .size(width)
        .title(title)
        .description(desc)
        .children(|ui| match &mut app.sheet {
            ActiveSheet::InstanceEditor {
                is_new,
                tab,
                draft,
                port_text,
                admin_port_text,
                hb_text,
                max_days_text,
            } => {
                ui.column().fill().gap(14).children(|ui| {
                    ui.tabs(tab, &INSTANCE_TABS).line();

                    ui.scroll().w_fill().h(Sizing::FILL).children(|ui| {
                        ui.column().w_fill().gap(12).py(4).children(|ui| match tab {
                            InstanceTab::Basic => {
                                ui.field("实例名称").children(|ui| {
                                    ui.text_input(&mut draft.name).w_fill();
                                });
                                ui.field("备注说明").children(|ui| {
                                    ui.text_input(&mut draft.remark)
                                        .placeholder("可选")
                                        .w_fill();
                                });
                                ui.field("用户前缀（user）").children(|ui| {
                                    ui.text_input(&mut draft.user)
                                        .placeholder("可选，多用户共享 frps 时使用")
                                        .w_fill();
                                });
                                ui.switch(&mut draft.auto_start, "随应用启动时自动连接");
                                ui.switch(&mut draft.auto_reconnect, "异常断开时自动重连");
                            }
                            InstanceTab::Server => {
                                ui.field("服务器地址（serverAddr）").children(|ui| {
                                    ui.text_input(&mut draft.server_addr)
                                        .placeholder("frp.example.com 或 IP")
                                        .w_fill();
                                });
                                ui.field("服务端口（serverPort）").children(|ui| {
                                    ui.text_input(port_text).placeholder("7000").w_fill();
                                });
                                ui.field("鉴权方式").children(|ui| {
                                    let auths = [
                                        (AuthMethod::Token, "Token"),
                                        (AuthMethod::None, "无鉴权"),
                                    ];
                                    ui.select(&mut draft.auth_method, &auths).w_fill();
                                });
                                if draft.auth_method == AuthMethod::Token {
                                    ui.field("鉴权 Token").children(|ui| {
                                        ui.text_input(&mut draft.auth_token)
                                            .placeholder("与 frps 的 auth.token 保持一致")
                                            .w_fill();
                                    });
                                }
                            }
                            InstanceTab::Transport => {
                                ui.field("传输协议").children(|ui| {
                                    let protos: Vec<_> = TransportProtocol::ALL
                                        .into_iter()
                                        .map(|p| (p, p.as_str().to_uppercase()))
                                        .collect();
                                    ui.select(&mut draft.transport.protocol, &protos).w_fill();
                                });
                                ui.field("心跳间隔（秒）").children(|ui| {
                                    ui.text_input(hb_text).placeholder("30").w_fill();
                                });
                                ui.switch(&mut draft.transport.tls_enable, "启用 TLS 加密传输");
                                ui.switch(
                                    &mut draft.transport.tcp_mux,
                                    "启用 TCP 多路复用（tcpMux）",
                                );
                            }
                            InstanceTab::WebServer => {
                                ui.switch(
                                    &mut draft.web_server.enabled,
                                    "启用本地管理接口（用于状态查询与热重载）",
                                );
                                ui.field("监听地址").children(|ui| {
                                    ui.text_input(&mut draft.web_server.addr).w_fill();
                                });
                                ui.field("管理端口").children(|ui| {
                                    ui.text_input(admin_port_text).placeholder("7400").w_fill();
                                });
                                ui.field("Basic Auth 用户名").children(|ui| {
                                    ui.text_input(&mut draft.web_server.user).w_fill();
                                });
                                ui.field("Basic Auth 密码").children(|ui| {
                                    ui.text_input(&mut draft.web_server.password).w_fill();
                                });
                                ui.field("日志级别").children(|ui| {
                                    let levels = [
                                        ("trace".to_string(), "trace"),
                                        ("debug".to_string(), "debug"),
                                        ("info".to_string(), "info"),
                                        ("warn".to_string(), "warn"),
                                        ("error".to_string(), "error"),
                                    ];
                                    ui.select(&mut draft.log.level, &levels).w_fill();
                                });
                                ui.field("日志保留天数").children(|ui| {
                                    ui.text_input(max_days_text).placeholder("3").w_fill();
                                });
                            }
                            InstanceTab::Toml => {
                                let preview = generate_frpc_toml(draft);
                                ui.row()
                                    .w_fill()
                                    .justify_between()
                                    .items_center()
                                    .children(|ui| {
                                        ui.text("兼容 fatedier/frp v0.6x+").text_size(12).muted();
                                        ui.copy_button(&preview).small();
                                    });
                                ui.column()
                                    .w_fill()
                                    .p(12)
                                    .rounded_md()
                                    .bg_muted()
                                    .bordered()
                                    .children(|ui| {
                                        ui.text(&preview).text_size(12).mono().selectable();
                                    });
                            }
                        });
                    });

                    ui.separator();

                    ui.row().w_fill().gap(8).justify_end().children(|ui| {
                        if ui.button("取消").ghost().clicked() {
                            close_sheet = true;
                        }
                        if !*is_new
                            && ui
                                .button("保存并重载")
                                .outline()
                                .icon(IconName::Refresh)
                                .clicked()
                        {
                            let mut saved = draft.clone();
                            apply_instance_numbers(
                                &mut saved,
                                port_text,
                                admin_port_text,
                                hb_text,
                                max_days_text,
                            );
                            save_instance = Some((*is_new, saved, true));
                        }
                        if ui.button("保存").primary().icon(IconName::Check).clicked() {
                            let mut saved = draft.clone();
                            apply_instance_numbers(
                                &mut saved,
                                port_text,
                                admin_port_text,
                                hb_text,
                                max_days_text,
                            );
                            save_instance = Some((*is_new, saved, false));
                        }
                    });
                });
            }
            ActiveSheet::ProxyEditor {
                instance_id,
                is_new,
                draft,
                local_port_text,
                remote_port_text,
                domains_text,
            } => {
                ui.column().fill().gap(14).children(|ui| {
                    ui.scroll().w_fill().h(Sizing::FILL).children(|ui| {
                        ui.column().w_fill().gap(12).py(4).children(|ui| {
                            ui.field("隧道名称").children(|ui| {
                                ui.text_input(&mut draft.name)
                                    .placeholder("例如 ssh-home")
                                    .w_fill();
                            });
                            ui.field("代理类型").children(|ui| {
                                let types: Vec<_> =
                                    ProxyType::ALL.into_iter().map(|p| (p, p.label())).collect();
                                ui.select(&mut draft.proxy_type, &types).w_fill();
                            });
                            ui.field("本地 IP（localIP）").children(|ui| {
                                ui.text_input(&mut draft.local_ip)
                                    .placeholder("127.0.0.1")
                                    .w_fill();
                            });
                            ui.field("本地端口（localPort）").children(|ui| {
                                ui.text_input(local_port_text).placeholder("8080").w_fill();
                            });

                            if draft.proxy_type.uses_remote_port() {
                                ui.field("远程端口（remotePort）").children(|ui| {
                                    ui.text_input(remote_port_text)
                                        .placeholder("留空则自动分配")
                                        .w_fill();
                                });
                            }
                            if draft.proxy_type.uses_domains() {
                                ui.field("自定义域名（逗号分隔）").children(|ui| {
                                    ui.text_input(domains_text)
                                        .placeholder("app.example.com, alt.example.com")
                                        .w_fill();
                                });
                                ui.field("子域名（subdomain）").children(|ui| {
                                    ui.text_input(&mut draft.subdomain)
                                        .placeholder("可选")
                                        .w_fill();
                                });
                            }
                            if draft.proxy_type.uses_secret_key() {
                                ui.field("共享密钥（secretKey）").children(|ui| {
                                    ui.text_input(&mut draft.secret_key)
                                        .placeholder("访问者需匹配此密钥")
                                        .w_fill();
                                });
                            }

                            ui.field("备注").children(|ui| {
                                ui.text_input(&mut draft.remark)
                                    .placeholder("可选")
                                    .w_fill();
                            });
                            ui.switch(&mut draft.enabled, "启用该隧道");
                            ui.switch(&mut draft.use_encryption, "启用内容加密（useEncryption）");
                            ui.switch(&mut draft.use_compression, "启用内容压缩（useCompression）");
                        });
                    });

                    ui.separator();

                    ui.row().w_fill().gap(8).justify_end().children(|ui| {
                        if ui.button("取消").ghost().clicked() {
                            close_sheet = true;
                        }
                        if ui.button("保存").primary().icon(IconName::Check).clicked() {
                            let mut saved = draft.clone();
                            saved.local_port =
                                local_port_text.trim().parse().unwrap_or(saved.local_port);
                            saved.remote_port = if remote_port_text.trim().is_empty() {
                                None
                            } else {
                                remote_port_text.trim().parse().ok()
                            };
                            saved.custom_domains = domains_text
                                .split(',')
                                .map(|s| s.trim().to_string())
                                .filter(|s| !s.is_empty())
                                .collect();
                            save_proxy = Some((instance_id.clone(), *is_new, saved));
                        }
                    });
                });
            }
            ActiveSheet::InstanceLogs { instance_id, .. } => {
                ui.column().fill().gap(10).children(|ui| {
                    ui.row()
                        .w_fill()
                        .justify_between()
                        .items_center()
                        .children(|ui| {
                            ui.text(format!("共 {} 条", logs_snapshot.len()))
                                .text_size(12)
                                .muted();
                            if ui
                                .button("清空")
                                .ghost()
                                .small()
                                .icon(IconName::Trash)
                                .clicked()
                            {
                                clear_log_id = Some(instance_id.clone());
                            }
                        });
                    if logs_snapshot.is_empty() {
                        ui.column()
                            .w_fill()
                            .h(Sizing::FILL)
                            .items_center()
                            .justify_center()
                            .children(|ui| {
                                ui.empty("暂无实例日志").icon(IconName::Terminal);
                            });
                    } else {
                        ui.list(logs_snapshot.len())
                            .row_height(24)
                            .stick_to_end()
                            .fill()
                            .bordered()
                            .rounded_md()
                            .show(|ui, idx| {
                                let e = &logs_snapshot[idx];
                                let col = log_level_color(ui, e.level);
                                ui.row()
                                    .w_fill()
                                    .h(24)
                                    .px(8)
                                    .gap(8)
                                    .items_center()
                                    .children(|ui| {
                                        ui.text(&e.timestamp).text_size(11).mono().muted().w(62);
                                        ui.text(e.level.label())
                                            .text_size(11)
                                            .mono()
                                            .text_color(col)
                                            .w(42);
                                        ui.text(&e.message).text_size(11).mono().truncate();
                                    });
                            });
                    }
                });
            }
            ActiveSheet::None => {}
        });

    if ui.dialog_dismissed("main-sheet") {
        app.sheet = ActiveSheet::None;
    }

    if let Some((is_new, inst, should_reload)) = save_instance {
        let id = inst.id.clone();
        let name = inst.name.clone();
        if is_new {
            app.config.instances.push(inst);
        } else if let Some(slot) = app.config.instances.iter_mut().find(|i| i.id == id) {
            *slot = inst;
        }
        app.save_config();
        app.sheet_close_pending = true;
        app.sheet = ActiveSheet::None;
        app.notify(Tone::Success, format!("已保存实例「{name}」"));
        if should_reload && app.manager.runtime(&id).state == ProcessState::Running {
            app.reload_instance_by_id(&id);
        }
    }

    if let Some((inst_id, is_new, proxy)) = save_proxy {
        let pname = proxy.name.clone();
        if let Some(inst) = app.config.instances.iter_mut().find(|i| i.id == inst_id) {
            if is_new {
                inst.proxies.push(proxy);
            } else if let Some(slot) = inst.proxies.iter_mut().find(|p| p.id == proxy.id) {
                *slot = proxy;
            }
        }
        app.save_config();
        app.sheet_close_pending = true;
        app.sheet = ActiveSheet::None;
        app.notify(Tone::Success, format!("已保存隧道「{pname}」"));
        if app.manager.runtime(&inst_id).state == ProcessState::Running {
            app.reload_instance_by_id(&inst_id);
        }
    }

    if let Some(id) = clear_log_id {
        app.manager.clear_logs(Some(&id));
    }

    if close_sheet {
        app.sheet_close_pending = true;
        app.sheet = ActiveSheet::None;
    }
}

fn apply_instance_numbers(
    inst: &mut frp_core::InstanceConfig,
    port_text: &str,
    admin_port_text: &str,
    hb_text: &str,
    max_days_text: &str,
) {
    if let Ok(p) = port_text.trim().parse::<u16>() {
        inst.server_port = p;
    }
    if let Ok(ap) = admin_port_text.trim().parse::<u16>() {
        inst.web_server.port = ap;
    }
    if let Ok(hb) = hb_text.trim().parse::<u32>() {
        inst.transport.heartbeat_interval = hb;
    }
    if let Ok(md) = max_days_text.trim().parse::<u32>() {
        inst.log.max_days = md;
    }
}
