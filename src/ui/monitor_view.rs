use crate::app::App;
use crate::ui::monitor_flow::{
    five_stop_gradient, flow_theme_index, format_bytes, format_rate, format_rate_string,
    hero_digit_lines_3x3, hero_digit_lines_5x5, hero_digits_width_5x5, resolve_flow_theme,
    velocity_glyph, BrailleWaveform, FlowLayout, FlowTheme, HeroMetric, ProcSort, FLOW_THEMES,
};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph};
use ratatui::Frame;

pub fn draw_monitor_v2(frame: &mut Frame, app: &mut App, area: Rect) {
    let ft = resolve_flow_theme(&app.monitor_flow_theme);

    if area.width < 38 || area.height < 12 {
        frame.render_widget(
            Paragraph::new(Span::styled(
                " Resize window to view Monitor",
                Style::default().fg(ft.dim),
            )),
            area,
        );
        return;
    }

    frame.render_widget(Block::default().style(Style::default().bg(ft.bg)), area);

    let effective_layout = app.monitor_flow_layout.effective(area.width, area.height);
    let telemetry_height = match effective_layout {
        FlowLayout::Hero => {
            if area.height >= 34 {
                17
            } else if area.height >= 28 {
                15
            } else {
                11
            }
        }
        FlowLayout::Compact => {
            if area.height >= 26 {
                10
            } else {
                8
            }
        }
        FlowLayout::Mini => 1,
    };

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),                // flow header row
            Constraint::Length(telemetry_height), // borderless Hero / Compact / Mini telemetry
            Constraint::Length(1),                // hairline
            Constraint::Length(1),                // Sub-tabs (Processes | Open Ports) + Sort + Filter
            Constraint::Length(1),                // hairline
            Constraint::Min(4),                   // Active table
            Constraint::Length(1),                // Footer keycaps
        ])
        .split(area);

    draw_flow_header(frame, app, &ft, effective_layout, rows[0]);

    match effective_layout {
        FlowLayout::Hero => draw_hero_view(frame, app, &ft, rows[1]),
        FlowLayout::Compact => draw_compact_view(frame, app, &ft, rows[1]),
        FlowLayout::Mini => draw_mini_view(frame, app, &ft, rows[1]),
    }

    draw_hairline(frame, rows[2], ft.border, ft.bg);
    draw_monitor_tabs(frame, app, &ft, rows[3]);
    draw_hairline(frame, rows[4], ft.border, ft.bg);

    if app.monitor_tab == 0 {
        draw_processes_table(frame, app, &ft, rows[5]);
    } else {
        draw_ports_table(frame, app, &ft, rows[5]);
    }

    draw_monitor_footer(frame, app, &ft, rows[6]);

    if app.monitor_theme_picker_open {
        draw_theme_picker_modal(frame, app, &ft, area);
    }
}

fn centered_content_rect(area: Rect, max_w: u16) -> Rect {
    let margin = if area.width > 44 { 4 } else { 2 };
    let w = area.width.saturating_sub(margin).min(max_w).max(1);
    let x = area.x + (area.width.saturating_sub(w)) / 2;
    Rect::new(x, area.y, w, area.height)
}

fn draw_flow_header(
    frame: &mut Frame,
    app: &mut App,
    ft: &FlowTheme,
    effective_layout: FlowLayout,
    area: Rect,
) {
    let hdr = centered_content_rect(area, 96);
    let mut x = hdr.x;
    let right_limit = hdr.x.saturating_add(hdr.width);

    // Brand mark: ∿ flow
    let brand = "flow";
    let bw = (brand.chars().count() as u16).min(right_limit.saturating_sub(x));
    if bw > 0 {
        frame.render_widget(
            Paragraph::new(Span::styled(
                brand,
                Style::default()
                    .fg(ft.text)
                    .bg(ft.bg)
                    .add_modifier(Modifier::BOLD),
            )),
            Rect::new(x, hdr.y, bw, 1),
        );
        x += bw + 2;
    }

    // Subtle metric switcher: NET · CPU · MEM · DISK (in Hero mode)
    if effective_layout == FlowLayout::Hero {
        let metrics = [
            HeroMetric::Net,
            HeroMetric::Cpu,
            HeroMetric::Mem,
            HeroMetric::Disk,
        ];
        for (i, metric) in metrics.iter().enumerate() {
            if i > 0 && x + 3 < right_limit {
                frame.render_widget(
                    Paragraph::new(Span::styled(" · ", Style::default().fg(ft.muted).bg(ft.bg))),
                    Rect::new(x, hdr.y, 3, 1),
                );
                x += 3;
            }
            let lbl = metric.label();
            let mw = lbl.chars().count() as u16;
            if x + mw >= right_limit {
                break;
            }
            let mr = Rect::new(x, hdr.y, mw, 1);
            app.hits.monitor_metric_pills.push((mr, *metric));
            let active = app.monitor_hero_metric == *metric;
            let style = if active {
                Style::default()
                    .fg(ft.primary)
                    .bg(ft.bg)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(ft.muted).bg(ft.bg)
            };
            frame.render_widget(Paragraph::new(Span::styled(lbl, style)), mr);
            x += mw;
        }
    }

    // Right-aligned status: ● iface · scale · [layout] · theme
    let iface_name = if app.telemetry.net.iface.is_empty() {
        "none"
    } else {
        app.telemetry.net.iface.as_str()
    };
    let net_active =
        app.telemetry.net.rx_bytes_per_sec > 1000 || app.telemetry.net.tx_bytes_per_sec > 1000;

    let theme_lbl = ft.name;
    let layout_lbl = format!("[{}]", effective_layout.label());
    let scale_lbl = app.monitor_flow_scale.label();
    let iface_lbl = format!("● {iface_name}");

    let mut rx = right_limit;

    // Theme badge
    let tw = theme_lbl.chars().count() as u16;
    if rx > x + tw + 1 {
        rx -= tw;
        let tr = Rect::new(rx, hdr.y, tw, 1);
        app.hits.monitor_theme_btn = Some(tr);
        frame.render_widget(
            Paragraph::new(Span::styled(theme_lbl, Style::default().fg(ft.dim).bg(ft.bg))),
            tr,
        );
    }

    // Layout badge
    let lw = layout_lbl.chars().count() as u16;
    if rx > x + lw + 3 {
        rx -= 3;
        frame.render_widget(
            Paragraph::new(Span::styled(" · ", Style::default().fg(ft.muted).bg(ft.bg))),
            Rect::new(rx, hdr.y, 3, 1),
        );
        rx -= lw;
        let lr = Rect::new(rx, hdr.y, lw, 1);
        app.hits.monitor_layout_btn = Some(lr);
        frame.render_widget(
            Paragraph::new(Span::styled(
                layout_lbl,
                Style::default().fg(ft.peak).bg(ft.bg),
            )),
            lr,
        );
    }

    // Scale badge
    let sw = scale_lbl.chars().count() as u16;
    if rx > x + sw + 3 {
        rx -= 3;
        frame.render_widget(
            Paragraph::new(Span::styled(" · ", Style::default().fg(ft.muted).bg(ft.bg))),
            Rect::new(rx, hdr.y, 3, 1),
        );
        rx -= sw;
        let sr = Rect::new(rx, hdr.y, sw, 1);
        app.hits.monitor_scale_btn = Some(sr);
        frame.render_widget(
            Paragraph::new(Span::styled(
                scale_lbl,
                Style::default().fg(ft.muted).bg(ft.bg),
            )),
            sr,
        );
    }

    // Interface badge
    let iw = iface_lbl.chars().count() as u16;
    if rx > x + iw + 3 {
        rx -= 3;
        frame.render_widget(
            Paragraph::new(Span::styled(" · ", Style::default().fg(ft.muted).bg(ft.bg))),
            Rect::new(rx, hdr.y, 3, 1),
        );
        rx -= iw;
        let ir = Rect::new(rx, hdr.y, iw, 1);
        app.hits.monitor_iface_btn = Some(ir);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    "● ",
                    Style::default()
                        .fg(if net_active { ft.primary } else { ft.muted })
                        .bg(ft.bg),
                ),
                Span::styled(iface_name, Style::default().fg(ft.dim).bg(ft.bg)),
            ])),
            ir,
        );
    }
}

struct HeroSpec {
    left_val: String,
    left_caption: Line<'static>,
    right_val: String,
    right_caption: Line<'static>,
    summary_left: Line<'static>,
    summary_right: Line<'static>,
    top_series: Vec<u64>,
    bot_series: Option<Vec<u64>>,
    fixed_max: Option<f64>,
}

fn build_hero_spec(app: &App, ft: &FlowTheme) -> HeroSpec {
    let bits = app.monitor_use_bits;
    let (l1, l5, l15) = app.telemetry.load_avg;
    let uptime = app.telemetry.uptime_formatted();
    let down_mid = five_stop_gradient(&ft.down_stops, 0.55);
    let up_mid = five_stop_gradient(&ft.up_stops, 0.55);

    match app.monitor_hero_metric {
        HeroMetric::Net => {
            let (rx_num, rx_unit) = format_rate(app.telemetry.net.rx_bytes_per_sec, bits);
            let (tx_num, tx_unit) = format_rate(app.telemetry.net.tx_bytes_per_sec, bits);
            let rx_pk = format_rate_string(app.telemetry.net.rx_peak_bps, bits);
            let tx_tot = format_bytes(app.telemetry.net.tx_session_bytes);
            let rx_tot = format_bytes(app.telemetry.net.rx_session_bytes);
            HeroSpec {
                left_val: rx_num,
                left_caption: Line::from(vec![
                    Span::styled("↓ ", Style::default().fg(down_mid).add_modifier(Modifier::BOLD)),
                    Span::styled(rx_unit, Style::default().fg(ft.dim)),
                    Span::styled(" · ", Style::default().fg(ft.muted)),
                    Span::styled(format!("peak {rx_pk}"), Style::default().fg(ft.muted)),
                ]),
                right_val: tx_num,
                right_caption: Line::from(vec![
                    Span::styled("↑ ", Style::default().fg(up_mid).add_modifier(Modifier::BOLD)),
                    Span::styled(tx_unit, Style::default().fg(ft.dim)),
                    Span::styled(" · ", Style::default().fg(ft.muted)),
                    Span::styled(format!("session {tx_tot}"), Style::default().fg(ft.muted)),
                ]),
                summary_left: Line::from(vec![
                    Span::styled("session  ", Style::default().fg(ft.muted)),
                    Span::styled("↓ ", Style::default().fg(down_mid)),
                    Span::styled(
                        format!("{rx_tot}   "),
                        Style::default().fg(ft.dim).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled("↑ ", Style::default().fg(up_mid)),
                    Span::styled(
                        tx_tot,
                        Style::default().fg(ft.dim).add_modifier(Modifier::BOLD),
                    ),
                ]),
                summary_right: Line::from(vec![
                    Span::styled("load ", Style::default().fg(ft.muted)),
                    Span::styled(format!("{l1:.2} {l5:.2}"), Style::default().fg(ft.dim)),
                    Span::styled(" · up ", Style::default().fg(ft.muted)),
                    Span::styled(uptime, Style::default().fg(ft.dim)),
                ]),
                top_series: app.telemetry.net.rx_history.iter().copied().collect(),
                bot_series: Some(app.telemetry.net.tx_history.iter().copied().collect()),
                fixed_max: None,
            }
        }
        HeroMetric::Cpu => {
            let pct = app.telemetry.cpu_total_pct;
            let cores = app.telemetry.cpu_cores_pct.len().max(1);
            let used_gb = app.telemetry.mem_used_mb as f64 / 1024.0;
            let tot_gb = app.telemetry.mem_total_mb as f64 / 1024.0;
            HeroSpec {
                left_val: pct.to_string(),
                left_caption: Line::from(vec![
                    Span::styled("% ", Style::default().fg(down_mid).add_modifier(Modifier::BOLD)),
                    Span::styled("cpu", Style::default().fg(ft.dim)),
                    Span::styled(" · ", Style::default().fg(ft.muted)),
                    Span::styled(
                        format!("{cores} cores · peak {}%", app.telemetry.cpu_peak_pct),
                        Style::default().fg(ft.muted),
                    ),
                ]),
                right_val: format!("{l1:.2}"),
                right_caption: Line::from(vec![
                    Span::styled("load ", Style::default().fg(up_mid).add_modifier(Modifier::BOLD)),
                    Span::styled("1m", Style::default().fg(ft.dim)),
                    Span::styled(" · ", Style::default().fg(ft.muted)),
                    Span::styled(format!("{l5:.2} {l15:.2}"), Style::default().fg(ft.muted)),
                ]),
                summary_left: Line::from(vec![
                    Span::styled("ram  ", Style::default().fg(ft.muted)),
                    Span::styled(
                        format!("{}% ", app.telemetry.mem_pct()),
                        Style::default().fg(ft.dim).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!("({used_gb:.1}/{tot_gb:.1} GB)"),
                        Style::default().fg(ft.muted),
                    ),
                ]),
                summary_right: Line::from(vec![
                    Span::styled("up ", Style::default().fg(ft.muted)),
                    Span::styled(uptime, Style::default().fg(ft.dim)),
                ]),
                top_series: app.telemetry.cpu_history.iter().copied().collect(),
                bot_series: None,
                fixed_max: Some(100.0),
            }
        }
        HeroMetric::Mem => {
            let pct = app.telemetry.mem_pct();
            let used_gb = app.telemetry.mem_used_mb as f64 / 1024.0;
            let tot_gb = app.telemetry.mem_total_mb as f64 / 1024.0;
            let swap_pct = (app.telemetry.swap_used_mb * 100)
                .checked_div(app.telemetry.swap_total_mb)
                .unwrap_or(0);
            let swap_used = app.telemetry.swap_used_mb as f64 / 1024.0;
            let swap_tot = app.telemetry.swap_total_mb as f64 / 1024.0;
            HeroSpec {
                left_val: pct.to_string(),
                left_caption: Line::from(vec![
                    Span::styled("% ", Style::default().fg(down_mid).add_modifier(Modifier::BOLD)),
                    Span::styled("ram", Style::default().fg(ft.dim)),
                    Span::styled(" · ", Style::default().fg(ft.muted)),
                    Span::styled(
                        format!("{used_gb:.1}/{tot_gb:.1} GB"),
                        Style::default().fg(ft.muted),
                    ),
                ]),
                right_val: swap_pct.to_string(),
                right_caption: Line::from(vec![
                    Span::styled("% ", Style::default().fg(up_mid).add_modifier(Modifier::BOLD)),
                    Span::styled("swap", Style::default().fg(ft.dim)),
                    Span::styled(" · ", Style::default().fg(ft.muted)),
                    Span::styled(
                        format!("{swap_used:.1}/{swap_tot:.1}G · peak {}%", app.telemetry.mem_peak_pct),
                        Style::default().fg(ft.muted),
                    ),
                ]),
                summary_left: Line::from(vec![
                    Span::styled("cpu  ", Style::default().fg(ft.muted)),
                    Span::styled(
                        format!("{}%  ", app.telemetry.cpu_total_pct),
                        Style::default().fg(ft.dim).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled("disk ", Style::default().fg(ft.muted)),
                    Span::styled(
                        format!("{}%", app.telemetry.disk_pct()),
                        Style::default().fg(ft.dim).add_modifier(Modifier::BOLD),
                    ),
                ]),
                summary_right: Line::from(vec![
                    Span::styled("load ", Style::default().fg(ft.muted)),
                    Span::styled(format!("{l1:.2} {l5:.2}"), Style::default().fg(ft.dim)),
                    Span::styled(" · up ", Style::default().fg(ft.muted)),
                    Span::styled(uptime, Style::default().fg(ft.dim)),
                ]),
                top_series: app.telemetry.mem_history.iter().copied().collect(),
                bot_series: None,
                fixed_max: Some(100.0),
            }
        }
        HeroMetric::Disk => {
            let (r_num, r_unit) = format_rate(app.telemetry.disk_io.read_bytes_per_sec, false);
            let (w_num, w_unit) = format_rate(app.telemetry.disk_io.write_bytes_per_sec, false);
            let r_pk = format_rate_string(app.telemetry.disk_io.read_peak_bps, false);
            let w_pk = format_rate_string(app.telemetry.disk_io.write_peak_bps, false);
            let disk_pct = app.telemetry.disk_pct();
            HeroSpec {
                left_val: r_num,
                left_caption: Line::from(vec![
                    Span::styled("R ", Style::default().fg(down_mid).add_modifier(Modifier::BOLD)),
                    Span::styled(r_unit, Style::default().fg(ft.dim)),
                    Span::styled(" · ", Style::default().fg(ft.muted)),
                    Span::styled(format!("peak {r_pk}"), Style::default().fg(ft.muted)),
                ]),
                right_val: w_num,
                right_caption: Line::from(vec![
                    Span::styled("W ", Style::default().fg(up_mid).add_modifier(Modifier::BOLD)),
                    Span::styled(w_unit, Style::default().fg(ft.dim)),
                    Span::styled(" · ", Style::default().fg(ft.muted)),
                    Span::styled(format!("peak {w_pk}"), Style::default().fg(ft.muted)),
                ]),
                summary_left: Line::from(vec![
                    Span::styled("root  ", Style::default().fg(ft.muted)),
                    Span::styled(
                        format!(
                            "{:.0}/{:.0} GB ({disk_pct}%)",
                            app.telemetry.disk_used_gb, app.telemetry.disk_total_gb
                        ),
                        Style::default().fg(ft.dim).add_modifier(Modifier::BOLD),
                    ),
                ]),
                summary_right: Line::from(vec![
                    Span::styled("load ", Style::default().fg(ft.muted)),
                    Span::styled(format!("{l1:.2} {l5:.2}"), Style::default().fg(ft.dim)),
                    Span::styled(" · up ", Style::default().fg(ft.muted)),
                    Span::styled(uptime, Style::default().fg(ft.dim)),
                ]),
                top_series: app.telemetry.disk_io.read_history.iter().copied().collect(),
                bot_series: Some(app.telemetry.disk_io.write_history.iter().copied().collect()),
                fixed_max: None,
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_centered_dual_digits(
    frame: &mut Frame,
    left_lines: &[Line<'static>],
    right_lines: &[Line<'static>],
    left_w: usize,
    right_w: usize,
    left_cap: Line<'static>,
    right_cap: Line<'static>,
    area: Rect,
) {
    let gap: u16 = if area.width >= 72 { 8 } else { 4 };
    let half = area.width.saturating_sub(gap) / 2;
    if half < 8 {
        return;
    }

    let left_rect = Rect::new(area.x, area.y, half, area.height);
    let right_rect = Rect::new(area.x + half + gap, area.y, half, area.height);
    let digit_rows = left_lines.len().min(right_lines.len());

    for r in 0..digit_rows {
        let y = area.y + r as u16;
        if y >= area.y + area.height {
            break;
        }
        let lx = left_rect.x + (half.saturating_sub(left_w as u16)) / 2;
        frame.render_widget(
            Paragraph::new(left_lines[r].clone()),
            Rect::new(lx, y, (left_w as u16).min(half), 1),
        );
        let rx = right_rect.x + (half.saturating_sub(right_w as u16)) / 2;
        frame.render_widget(
            Paragraph::new(right_lines[r].clone()),
            Rect::new(rx, y, (right_w as u16).min(half), 1),
        );
    }

    let cap_y = area.y + digit_rows as u16;
    if cap_y < area.y + area.height {
        let lcw = left_cap.width() as u16;
        let lcx = left_rect.x + (half.saturating_sub(lcw)) / 2;
        frame.render_widget(
            Paragraph::new(left_cap),
            Rect::new(lcx, cap_y, lcw.min(half), 1),
        );

        let rcw = right_cap.width() as u16;
        let rcx = right_rect.x + (half.saturating_sub(rcw)) / 2;
        frame.render_widget(
            Paragraph::new(right_cap),
            Rect::new(rcx, cap_y, rcw.min(half), 1),
        );
    }
}

fn draw_time_axis(frame: &mut Frame, ft: &FlowTheme, area: Rect) {
    if area.width < 12 || area.height == 0 {
        return;
    }
    let left_txt = "−60s";
    let right_txt = "now ";
    let lw = left_txt.chars().count();
    let rw = right_txt.chars().count() + 1;
    let gap = (area.width as usize).saturating_sub(lw + rw);
    let line = Line::from(vec![
        Span::styled(left_txt, Style::default().fg(ft.muted).bg(ft.bg)),
        Span::styled(" ".repeat(gap), Style::default().bg(ft.bg)),
        Span::styled(right_txt, Style::default().fg(ft.muted).bg(ft.bg)),
        Span::styled("▎", Style::default().fg(ft.primary).bg(ft.bg)),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}

fn draw_hero_view(frame: &mut Frame, app: &App, ft: &FlowTheme, area: Rect) {
    let content = centered_content_rect(area, 96);
    if content.height < 6 || content.width < 24 {
        return;
    }

    let spec = build_hero_spec(app, ft);
    let use_5x5 = content.height >= 14 && content.width >= 66;
    let digit_h: u16 = if use_5x5 { 6 } else { 4 }; // digits + caption row
    let show_top_gap = content.height >= 16;
    let show_summary = content.height >= 12;

    let mut constraints = Vec::new();
    if show_top_gap {
        constraints.push(Constraint::Length(1));
    }
    constraints.push(Constraint::Length(digit_h)); // big digits + captions
    if content.height >= 14 {
        constraints.push(Constraint::Length(1)); // spacer between digits & wave
    }
    constraints.push(Constraint::Min(3)); // borderless BrailleWaveform
    constraints.push(Constraint::Length(1)); // −60s ... now ▎
    if show_summary {
        constraints.push(Constraint::Length(1)); // hairline
        constraints.push(Constraint::Length(1)); // summary strip
    }

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(constraints)
        .split(content);

    let mut ci = 0usize;
    if show_top_gap {
        ci += 1;
    }

    let digits_area = chunks[ci];
    ci += 1;
    if use_5x5 {
        let l_lines = hero_digit_lines_5x5(&spec.left_val, &ft.down_stops, ft.bg);
        let r_lines = hero_digit_lines_5x5(&spec.right_val, &ft.up_stops, ft.bg);
        let lw = hero_digits_width_5x5(&spec.left_val);
        let rw = hero_digits_width_5x5(&spec.right_val);
        draw_centered_dual_digits(
            frame,
            &l_lines,
            &r_lines,
            lw,
            rw,
            spec.left_caption,
            spec.right_caption,
            digits_area,
        );
    } else {
        let l_lines = hero_digit_lines_3x3(&spec.left_val, &ft.down_stops, ft.bg);
        let r_lines = hero_digit_lines_3x3(&spec.right_val, &ft.up_stops, ft.bg);
        let lw = spec.left_val.chars().count() * 4 - usize::from(!spec.left_val.is_empty());
        let rw = spec.right_val.chars().count() * 4 - usize::from(!spec.right_val.is_empty());
        draw_centered_dual_digits(
            frame,
            &l_lines,
            &r_lines,
            lw,
            rw,
            spec.left_caption,
            spec.right_caption,
            digits_area,
        );
    }

    if content.height >= 14 {
        ci += 1; // spacer
    }

    let wave_area = chunks[ci];
    ci += 1;
    let wf = BrailleWaveform::new(&spec.top_series, ft)
        .bottom(spec.bot_series.as_deref())
        .scale(app.monitor_flow_scale)
        .show_grid(app.monitor_show_grid)
        .fixed_max(spec.fixed_max)
        .bg(ft.bg);
    frame.render_widget(wf, wave_area);

    let time_area = chunks[ci];
    ci += 1;
    draw_time_axis(frame, ft, time_area);

    if show_summary {
        draw_hairline(frame, chunks[ci], ft.border, ft.bg);
        let sum_area = chunks[ci + 1];
        let lw = spec.summary_left.width() as u16;
        let rw = spec.summary_right.width() as u16;
        frame.render_widget(
            Paragraph::new(spec.summary_left),
            Rect::new(sum_area.x, sum_area.y, lw.min(sum_area.width), 1),
        );
        if sum_area.width > lw + rw + 2 {
            frame.render_widget(
                Paragraph::new(spec.summary_right),
                Rect::new(sum_area.x + sum_area.width - rw, sum_area.y, rw, 1),
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_compact_rail_row(
    frame: &mut Frame,
    area: Rect,
    rail_color: Color,
    label: &str,
    arrow: &str,
    value: &str,
    trend: &str,
    right_label: &str,
    right_val: &str,
    ft: &FlowTheme,
) {
    if area.width < 20 || area.height == 0 {
        return;
    }
    let left = Line::from(vec![
        Span::styled("▌ ", Style::default().fg(rail_color).bg(ft.bg).add_modifier(Modifier::BOLD)),
        Span::styled(format!("{label:<5} "), Style::default().fg(ft.dim).bg(ft.bg)),
        Span::styled(format!("{arrow} "), Style::default().fg(rail_color).bg(ft.bg).add_modifier(Modifier::BOLD)),
        Span::styled(
            format!("{value:<10} "),
            Style::default().fg(ft.text).bg(ft.bg).add_modifier(Modifier::BOLD),
        ),
        Span::styled(trend.to_string(), Style::default().fg(ft.muted).bg(ft.bg)),
    ]);
    let right = Line::from(vec![
        Span::styled(format!("{right_label} "), Style::default().fg(ft.muted).bg(ft.bg)),
        Span::styled(right_val.to_string(), Style::default().fg(ft.dim).bg(ft.bg).add_modifier(Modifier::BOLD)),
    ]);
    let lw = left.width() as u16;
    let rw = right.width() as u16;
    frame.render_widget(
        Paragraph::new(left),
        Rect::new(area.x, area.y, lw.min(area.width), 1),
    );
    if area.width > lw + rw + 2 {
        frame.render_widget(
            Paragraph::new(right),
            Rect::new(area.x + area.width - rw, area.y, rw, 1),
        );
    }
}

fn draw_compact_view(frame: &mut Frame, app: &App, ft: &FlowTheme, area: Rect) {
    let content = centered_content_rect(area, 90);
    if content.height < 6 || content.width < 24 {
        return;
    }

    let show_disk_row = content.height >= 10;
    let mut constraints = vec![
        Constraint::Length(1), // CPU rail
        Constraint::Length(1), // RAM rail
        Constraint::Length(1), // NET down rail
        Constraint::Length(1), // NET up rail
    ];
    if show_disk_row {
        constraints.push(Constraint::Length(1)); // DISK rail
    }
    constraints.push(Constraint::Min(3)); // Compact mirrored wave
    constraints.push(Constraint::Length(1)); // Time axis

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(constraints)
        .split(content);

    let cpu_hist: Vec<u64> = app.telemetry.cpu_history.iter().copied().collect();
    let mem_hist: Vec<u64> = app.telemetry.mem_history.iter().copied().collect();
    let net_rx: Vec<u64> = app.telemetry.net.rx_history.iter().copied().collect();
    let net_tx: Vec<u64> = app.telemetry.net.tx_history.iter().copied().collect();

    let bits = app.monitor_use_bits;
    let used_gb = app.telemetry.mem_used_mb as f64 / 1024.0;
    let tot_gb = app.telemetry.mem_total_mb as f64 / 1024.0;

    draw_compact_rail_row(
        frame,
        chunks[0],
        ft.primary,
        "cpu",
        "·",
        &format!("{}%", app.telemetry.cpu_total_pct),
        velocity_glyph(&cpu_hist),
        "peak",
        &format!("{}%", app.telemetry.cpu_peak_pct),
        ft,
    );
    draw_compact_rail_row(
        frame,
        chunks[1],
        ft.secondary,
        "ram",
        "·",
        &format!("{}%", app.telemetry.mem_pct()),
        velocity_glyph(&mem_hist),
        "used",
        &format!("{used_gb:.1}/{tot_gb:.1}G"),
        ft,
    );
    draw_compact_rail_row(
        frame,
        chunks[2],
        five_stop_gradient(&ft.down_stops, 0.6),
        "down",
        "↓",
        &format_rate_string(app.telemetry.net.rx_bytes_per_sec, bits),
        velocity_glyph(&net_rx),
        "peak",
        &format_rate_string(app.telemetry.net.rx_peak_bps, bits),
        ft,
    );
    draw_compact_rail_row(
        frame,
        chunks[3],
        five_stop_gradient(&ft.up_stops, 0.6),
        "up",
        "↑",
        &format_rate_string(app.telemetry.net.tx_bytes_per_sec, bits),
        velocity_glyph(&net_tx),
        "peak",
        &format_rate_string(app.telemetry.net.tx_peak_bps, bits),
        ft,
    );

    let mut ci = 4;
    if show_disk_row {
        let disk_r: Vec<u64> = app.telemetry.disk_io.read_history.iter().copied().collect();
        draw_compact_rail_row(
            frame,
            chunks[ci],
            ft.peak,
            "disk",
            "R",
            &format_rate_string(app.telemetry.disk_io.read_bytes_per_sec, false),
            velocity_glyph(&disk_r),
            "W",
            &format!(
                "{} ({}%)",
                format_rate_string(app.telemetry.disk_io.write_bytes_per_sec, false),
                app.telemetry.disk_pct()
            ),
            ft,
        );
        ci += 1;
    }

    let wf = BrailleWaveform::new(&net_rx, ft)
        .bottom(Some(&net_tx))
        .scale(app.monitor_flow_scale)
        .show_grid(app.monitor_show_grid)
        .bg(ft.bg);
    frame.render_widget(wf, chunks[ci]);
    draw_time_axis(frame, ft, chunks[ci + 1]);
}

fn compact_rate(bytes_per_sec: u64, bits: bool) -> String {
    let (n, u) = format_rate(bytes_per_sec, bits);
    let short_u = u.trim_end_matches("/s").trim_end_matches('B').trim_end_matches('b');
    let suffix = if short_u.is_empty() {
        if bits { "b" } else { "B" }
    } else {
        short_u
    };
    format!("{n}{suffix}")
}

fn draw_mini_view(frame: &mut Frame, app: &App, ft: &FlowTheme, area: Rect) {
    let bits = app.monitor_use_bits;
    let (rx, tx) = if area.width < 62 {
        (
            compact_rate(app.telemetry.net.rx_bytes_per_sec, bits),
            compact_rate(app.telemetry.net.tx_bytes_per_sec, bits),
        )
    } else {
        (
            format_rate_string(app.telemetry.net.rx_bytes_per_sec, bits),
            format_rate_string(app.telemetry.net.tx_bytes_per_sec, bits),
        )
    };
    let mut spans = vec![
        Span::styled(" CPU ", Style::default().fg(ft.muted)),
        Span::styled(
            format!("{}%", app.telemetry.cpu_total_pct),
            Style::default().fg(ft.primary).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" │ RAM ", Style::default().fg(ft.muted)),
        Span::styled(
            format!("{}%", app.telemetry.mem_pct()),
            Style::default().fg(ft.primary).add_modifier(Modifier::BOLD),
        ),
    ];
    let net_seg_len = 8 + rx.chars().count() + tx.chars().count();
    let cur_len: usize = spans.iter().map(|s| s.content.chars().count()).sum();
    if cur_len + net_seg_len <= area.width as usize {
        spans.push(Span::styled(" │ NET ", Style::default().fg(ft.muted)));
        spans.push(Span::styled(format!("↓{rx} "), Style::default().fg(ft.primary)));
        spans.push(Span::styled(format!("↑{tx}"), Style::default().fg(ft.secondary)));
    }
    let disk_lbl = format!("{}%", app.telemetry.disk_pct());
    let disk_seg_len = 8 + disk_lbl.chars().count();
    let cur_len2: usize = spans.iter().map(|s| s.content.chars().count()).sum();
    if cur_len2 + disk_seg_len <= area.width as usize {
        spans.push(Span::styled(" │ DSK ", Style::default().fg(ft.muted)));
        spans.push(Span::styled(disk_lbl, Style::default().fg(ft.peak)));
    }
    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::default().bg(ft.surface)),
        area,
    );
}

fn draw_monitor_tabs(frame: &mut Frame, app: &mut App, ft: &FlowTheme, area: Rect) {
    frame.render_widget(Block::default().style(Style::default().bg(ft.bg)), area);
    let tabs = [
        (0usize, format!(" Processes ({}) ", app.telemetry.processes.len())),
        (1usize, format!(" Open Ports ({}) ", app.telemetry.ports.len())),
    ];
    let mut x = area.x + 1;
    let right_edge = area.x.saturating_add(area.width);
    for (idx, label) in tabs {
        if x >= right_edge {
            break;
        }
        let w = (label.chars().count() as u16).min(right_edge.saturating_sub(x));
        if w == 0 {
            break;
        }
        let rect = Rect::new(x, area.y, w, 1);
        app.hits.monitor_tabs.push((rect, idx));
        let active = app.monitor_tab == idx;
        let style = if active {
            Style::default()
                .bg(ft.primary)
                .fg(ft.bg)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().bg(ft.bg).fg(ft.dim)
        };
        frame.render_widget(Paragraph::new(Span::styled(label, style)), rect);
        x += w + 1;
    }

    if app.monitor_tab == 0 {
        let sort_lbl = format!(" Sort: {} ", app.monitor_proc_sort.label());
        let sw = sort_lbl.chars().count() as u16;
        if x + sw + 2 < right_edge {
            let sr = Rect::new(x, area.y, sw, 1);
            app.hits.monitor_sort_btn = Some(sr);
            frame.render_widget(
                Paragraph::new(Span::styled(
                    sort_lbl,
                    Style::default().bg(ft.surface).fg(ft.secondary),
                )),
                sr,
            );
        }
    }

    let search_w = 22u16;
    if area.width > (x - area.x) + search_w + 2 {
        let sr = Rect::new(area.x + area.width - search_w - 1, area.y, search_w, 1);
        let clean_q = crate::notifications::sanitize_ipc_text(&app.monitor_query);
        let q_max = search_w.saturating_sub(5) as usize;
        let q_chars: Vec<char> = clean_q.chars().collect();
        let q_shown = if q_max == 0 {
            String::new()
        } else if q_chars.len() <= q_max {
            clean_q
        } else {
            let tail: String = q_chars[q_chars.len() - q_max.saturating_sub(1)..].iter().collect();
            format!("…{tail}")
        };
        let text = if app.monitor_query.is_empty() && !app.monitor_search_active {
            " / Filter".to_string()
        } else if app.monitor_search_active {
            format!(" / {q_shown}▏")
        } else {
            format!(" / {q_shown}")
        };
        app.hits.monitor_filter_btn = Some(sr);
        frame.render_widget(
            Paragraph::new(Span::styled(
                text,
                Style::default()
                    .bg(ft.surface)
                    .fg(if app.monitor_search_active { ft.text } else { ft.muted }),
            )),
            sr,
        );
    }
}

fn draw_processes_table(frame: &mut Frame, app: &mut App, ft: &FlowTheme, area: Rect) {
    let filtered = app.sorted_filtered_processes();

    if area.height < 2 {
        return;
    }

    let sort_mark = |target: ProcSort, label: &str| -> String {
        if app.monitor_proc_sort == target {
            format!("{label}▾")
        } else {
            label.to_string()
        }
    };

    let compact_cols = area.width < 68;
    let hdr_text = if compact_cols {
        format!(
            "  {:<6} {:<14} {:>7} {:>8}",
            sort_mark(ProcSort::Pid, "PID"),
            "Process",
            sort_mark(ProcSort::Cpu, "CPU%"),
            sort_mark(ProcSort::Memory, "Mem"),
        )
    } else {
        format!(
            "   {:<8} {:<22} {:<6} {:>7} {:<7} {:>9}",
            sort_mark(ProcSort::Pid, "PID"),
            "Process",
            "State",
            sort_mark(ProcSort::Cpu, "CPU%"),
            "Threads",
            sort_mark(ProcSort::Memory, "Memory"),
        )
    };
    let hdr = Line::from(Span::styled(
        hdr_text,
        Style::default().fg(ft.muted).add_modifier(Modifier::BOLD),
    ));
    frame.render_widget(Paragraph::new(hdr), Rect::new(area.x, area.y, area.width, 1));

    let max_rows = (area.height - 1) as usize;
    let selected = app.proc_selected.min(filtered.len().saturating_sub(1));
    let start = if selected >= max_rows && max_rows > 0 {
        selected + 1 - max_rows
    } else {
        0
    };

    for (offset, (idx, proc_item)) in filtered
        .iter()
        .enumerate()
        .skip(start)
        .take(max_rows)
        .enumerate()
    {
        let y = area.y + 1 + offset as u16;
        let row_rect = Rect::new(area.x, y, area.width, 1);
        app.hits.monitor_rows.push((row_rect, idx));

        let is_sel = idx == selected;
        let bg = if is_sel { ft.surface } else { ft.bg };
        frame.render_widget(Block::default().style(Style::default().bg(bg)), row_rect);

        let state_color = match proc_item.state {
            'R' => ft.primary,
            'Z' => ft.peak,
            _ => ft.muted,
        };
        let cpu_color = if proc_item.cpu_pct >= 50.0 {
            ft.peak
        } else if proc_item.cpu_pct >= 10.0 {
            ft.secondary
        } else {
            ft.dim
        };
        let line = if compact_cols {
            let name: String = proc_item.name.chars().take(13).collect();
            Line::from(vec![
                Span::styled(
                    if is_sel { "▌" } else { " " },
                    Style::default().fg(ft.primary).bg(bg),
                ),
                Span::styled(
                    format!(" {:<6} ", proc_item.pid),
                    Style::default().fg(ft.muted).bg(bg),
                ),
                Span::styled(
                    format!("{name:<14} "),
                    Style::default()
                        .fg(if is_sel { ft.text } else { ft.dim })
                        .bg(bg)
                        .add_modifier(if is_sel { Modifier::BOLD } else { Modifier::empty() }),
                ),
                Span::styled(
                    format!("{:>6.1}% ", proc_item.cpu_pct),
                    Style::default().fg(cpu_color).bg(bg),
                ),
                Span::styled(
                    format!("{:>5.1}M", proc_item.mem_mb),
                    Style::default().fg(ft.text).bg(bg),
                ),
            ])
        } else {
            let name: String = proc_item.name.chars().take(21).collect();
            Line::from(vec![
                Span::styled(
                    if is_sel { "▌ " } else { "  " },
                    Style::default().fg(ft.primary).bg(bg),
                ),
                Span::styled(
                    format!("{:<8} ", proc_item.pid),
                    Style::default().fg(ft.muted).bg(bg),
                ),
                Span::styled(
                    format!("{name:<22} "),
                    Style::default()
                        .fg(if is_sel { ft.text } else { ft.dim })
                        .bg(bg)
                        .add_modifier(if is_sel { Modifier::BOLD } else { Modifier::empty() }),
                ),
                Span::styled(
                    format!("● {:<4} ", proc_item.state),
                    Style::default().fg(state_color).bg(bg),
                ),
                Span::styled(
                    format!("{:>6.1}% ", proc_item.cpu_pct),
                    Style::default().fg(cpu_color).bg(bg),
                ),
                Span::styled(
                    format!("{:<7} ", proc_item.threads),
                    Style::default().fg(ft.muted).bg(bg),
                ),
                Span::styled(
                    format!("{:>6.1} MB", proc_item.mem_mb),
                    Style::default().fg(ft.text).bg(bg),
                ),
            ])
        };
        frame.render_widget(Paragraph::new(line), row_rect);

        let kill_lbl = " Kill ";
        let kw = kill_lbl.chars().count() as u16;
        if area.width > 72 {
            let kr = Rect::new(area.x + area.width - kw - 1, y, kw, 1);
            app.hits.monitor_kill_btns.push((kr, proc_item.pid));
            frame.render_widget(
                Paragraph::new(Span::styled(
                    kill_lbl,
                    Style::default().bg(ft.surface).fg(ft.peak),
                )),
                kr,
            );
        }
    }
}

fn draw_ports_table(frame: &mut Frame, app: &mut App, ft: &FlowTheme, area: Rect) {
    if area.height < 2 {
        return;
    }

    let hdr = Line::from(Span::styled(
        format!(
            "   {:<8} {:<8} {:<20} {:<20} {:<8}",
            "Proto", "Port", "Address", "Process", "PID"
        ),
        Style::default().fg(ft.muted).add_modifier(Modifier::BOLD),
    ));
    frame.render_widget(Paragraph::new(hdr), Rect::new(area.x, area.y, area.width, 1));

    if app.telemetry.ports.is_empty() {
        frame.render_widget(
            Paragraph::new(Span::styled(
                "   No listening TCP/UDP ports detected.",
                Style::default().fg(ft.muted),
            )),
            Rect::new(area.x, area.y + 1, area.width, 1),
        );
        return;
    }

    let max_rows = (area.height - 1) as usize;
    let selected = app
        .port_selected
        .min(app.telemetry.ports.len().saturating_sub(1));
    let start = if selected >= max_rows && max_rows > 0 {
        selected + 1 - max_rows
    } else {
        0
    };

    for (offset, (idx, entry)) in app
        .telemetry
        .ports
        .iter()
        .enumerate()
        .skip(start)
        .take(max_rows)
        .enumerate()
    {
        let y = area.y + 1 + offset as u16;
        let row_rect = Rect::new(area.x, y, area.width, 1);
        app.hits.monitor_rows.push((row_rect, idx));

        let is_sel = idx == selected;
        let bg = if is_sel { ft.surface } else { ft.bg };
        frame.render_widget(Block::default().style(Style::default().bg(bg)), row_rect);

        let pid_str = entry
            .pid
            .map(|p| p.to_string())
            .unwrap_or_else(|| "—".to_string());
        let addr: String = entry.bind_addr.chars().take(19).collect();
        let proc_name: String = entry.process.chars().take(19).collect();

        let line = Line::from(vec![
            Span::styled(
                if is_sel { "▌ " } else { "  " },
                Style::default().fg(ft.primary).bg(bg),
            ),
            Span::styled(
                format!("{:<8} ", entry.proto),
                Style::default().fg(ft.muted).bg(bg),
            ),
            Span::styled(
                format!(":{:<7} ", entry.port),
                Style::default()
                    .fg(ft.primary)
                    .bg(bg)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{addr:<20} "),
                Style::default().fg(ft.dim).bg(bg),
            ),
            Span::styled(
                format!("{proc_name:<20} "),
                Style::default().fg(ft.text).bg(bg),
            ),
            Span::styled(
                format!("{pid_str:<8}"),
                Style::default().fg(ft.muted).bg(bg),
            ),
        ]);
        frame.render_widget(Paragraph::new(line), row_rect);

        if let Some(pid) = entry.pid {
            let kill_lbl = " Kill ";
            let kw = kill_lbl.chars().count() as u16;
            if area.width > 68 {
                let kr = Rect::new(area.x + area.width - kw - 1, y, kw, 1);
                app.hits.monitor_kill_btns.push((kr, pid));
                frame.render_widget(
                    Paragraph::new(Span::styled(
                        kill_lbl,
                        Style::default().bg(ft.surface).fg(ft.peak),
                    )),
                    kr,
                );
            }
        }
    }
}

fn draw_monitor_footer(frame: &mut Frame, app: &App, ft: &FlowTheme, area: Rect) {
    frame.render_widget(Block::default().style(Style::default().bg(ft.surface)), area);
    let hints = [
        ("Tab", "Metric"),
        ("m", "Mode"),
        ("t", "Theme"),
        ("s", "Sort"),
        ("/", "Filter"),
        ("x", "Kill"),
        ("S", "Scale"),
        ("G", "Grid"),
        ("b", "Bits"),
        ("i", "If"),
        ("r", "Rst"),
    ];
    let mut spans = vec![Span::styled(" ", Style::default().bg(ft.surface))];
    let mut used = 1usize;
    let right = format!("{} ", app.telemetry.hostname);
    let rw = right.chars().count();
    let show_host = (area.width as usize) >= rw + 28;
    let hint_budget = if show_host {
        (area.width as usize).saturating_sub(rw + 1)
    } else {
        area.width as usize
    };

    for (k, d) in hints {
        let seg_len = k.chars().count() + d.chars().count() + 4;
        if used + seg_len > hint_budget {
            break;
        }
        spans.push(Span::styled(
            format!(" {k} "),
            Style::default().bg(ft.bg).fg(ft.text),
        ));
        spans.push(Span::styled(
            format!("{d} "),
            Style::default().bg(ft.surface).fg(ft.muted),
        ));
        used += seg_len;
    }

    if show_host && (area.width as usize) > used + rw {
        let pad = (area.width as usize) - used - rw;
        spans.push(Span::styled(" ".repeat(pad), Style::default().bg(ft.surface)));
        spans.push(Span::styled(
            right,
            Style::default().bg(ft.surface).fg(ft.dim),
        ));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn draw_theme_picker_modal(frame: &mut Frame, app: &mut App, ft: &FlowTheme, area: Rect) {
    let modal_w = 64u16.min(area.width.saturating_sub(4));
    let modal_h = (FLOW_THEMES.len() as u16 + 5).min(area.height.saturating_sub(2));
    if modal_w < 28 || modal_h < 8 {
        return;
    }
    let mx = area.x + (area.width - modal_w) / 2;
    let my = area.y + (area.height - modal_h) / 2;
    let modal_rect = Rect::new(mx, my, modal_w, modal_h);
    app.hits.monitor_theme_modal = Some(modal_rect);

    frame.render_widget(Clear, modal_rect);
    let block = Block::default()
        .title(Line::from(vec![
            Span::styled(
                " themes ",
                Style::default()
                    .fg(ft.text)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("choose a palette ", Style::default().fg(ft.dim)),
        ]))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(ft.border_focus))
        .style(Style::default().bg(ft.bg));
    let inner = block.inner(modal_rect);
    frame.render_widget(block, modal_rect);

    let active_idx = flow_theme_index(&app.monitor_flow_theme);
    let visible = inner.height.saturating_sub(2) as usize;
    let start_idx = if visible >= FLOW_THEMES.len() {
        0
    } else {
        active_idx
            .saturating_sub(visible / 2)
            .min(FLOW_THEMES.len().saturating_sub(visible))
    };

    for (offset, (i, theme_item)) in FLOW_THEMES
        .iter()
        .enumerate()
        .skip(start_idx)
        .take(visible)
        .enumerate()
    {
        let resolved = resolve_flow_theme(theme_item.slug);
        let y = inner.y + offset as u16;
        let row_r = Rect::new(inner.x, y, inner.width, 1);
        app.hits.monitor_theme_rows.push((row_r, i));

        let is_sel = i == active_idx;
        let bg = if is_sel { ft.surface } else { ft.bg };
        let desc_budget = inner.width.saturating_sub(26) as usize;
        let desc: String = theme_item.description.chars().take(desc_budget).collect();
        let line = Line::from(vec![
            Span::styled(
                if is_sel { " > " } else { "   " },
                Style::default()
                    .fg(ft.primary)
                    .bg(bg)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                "d",
                Style::default()
                    .fg(resolved.primary)
                    .bg(bg)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" ", Style::default().bg(bg)),
            Span::styled(
                "u  ",
                Style::default()
                    .fg(resolved.secondary)
                    .bg(bg)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{:<14} ", theme_item.name),
                Style::default()
                    .fg(if is_sel { ft.text } else { ft.dim })
                    .bg(bg)
                    .add_modifier(if is_sel { Modifier::BOLD } else { Modifier::empty() }),
            ),
            Span::styled(
                desc,
                Style::default()
                    .fg(if is_sel { ft.dim } else { ft.muted })
                    .bg(bg),
            ),
        ]);
        frame.render_widget(Paragraph::new(line).style(Style::default().bg(bg)), row_r);
    }

    if inner.height >= 2 {
        let hint_y = inner.y + inner.height - 1;
        frame.render_widget(
            Paragraph::new(Span::styled(
                " j/k preview · enter apply · esc cancel",
                Style::default().fg(ft.muted).bg(ft.bg),
            )),
            Rect::new(inner.x, hint_y, inner.width, 1),
        );
    }
}

fn draw_hairline(
    frame: &mut Frame,
    area: Rect,
    color: ratatui::style::Color,
    bg: ratatui::style::Color,
) {
    let line = "─".repeat(area.width as usize);
    frame.render_widget(
        Paragraph::new(Span::styled(line, Style::default().fg(color).bg(bg))),
        area,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::TermosConfig;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    fn render_monitor_to_lines(app: &mut App, w: u16, h: u16) -> Vec<String> {
        let backend = TestBackend::new(w, h);
        let mut term = Terminal::new(backend).expect("test terminal");
        term.draw(|frame| {
            let area = frame.area();
            draw_monitor_v2(frame, app, area);
        })
        .expect("draw monitor");
        let buf = term.backend().buffer();
        (0..h)
            .map(|y| {
                (0..w)
                    .map(|x| buf.cell((x, y)).map(|c| c.symbol()).unwrap_or(" "))
                    .collect::<String>()
            })
            .collect()
    }

    #[test]
    fn monitor_renders_cleanly_at_100x32_70x22_and_50x16() {
        let cfg = TermosConfig::default();
        let mut app = App::new(&cfg, None, true).expect("app");
        app.telemetry.hostname = "termos-box".to_string();
        app.telemetry.net.iface = "eth0".to_string();
        app.telemetry.net.rx_bytes_per_sec = 4_520_000;
        app.telemetry.net.tx_bytes_per_sec = 1_240_000;
        app.telemetry.net.rx_history
            .extend([100_000, 500_000, 2_000_000, 4_520_000]);
        app.telemetry.net.tx_history
            .extend([50_000, 200_000, 800_000, 1_240_000]);
        app.telemetry.processes = vec![crate::sysinfo::ProcEntry {
            pid: 1234,
            name: "rust-analyzer".to_string(),
            state: 'R',
            mem_mb: 256.4,
            threads: 12,
            cpu_pct: 42.5,
        }];

        // 100x32 Hero
        app.monitor_flow_layout = FlowLayout::Hero;
        let lines_100 = render_monitor_to_lines(&mut app, 100, 32);
        assert!(lines_100[0].contains("flow"));
        assert!(lines_100[0].contains("[hero]"));
        assert!(lines_100[0].contains("TermOS Sync"));
        assert!(lines_100.iter().any(|l| l.contains("┈┈┈┈")));
        assert!(lines_100.iter().any(|l| l.contains("−60s") && l.contains("now")));
        assert!(lines_100[31].contains("termos-box"));

        // 70x22 Compact
        app.monitor_flow_layout = FlowLayout::Compact;
        let lines_70 = render_monitor_to_lines(&mut app, 70, 22);
        assert!(lines_70[0].contains("[compact]"));
        assert!(lines_70.iter().any(|l| l.contains("▌ cpu")));
        assert!(lines_70.iter().any(|l| l.contains("▌ down")));

        // 50x16 Mini (auto-stepped down)
        app.monitor_flow_layout = FlowLayout::Hero;
        let lines_50 = render_monitor_to_lines(&mut app, 50, 16);
        assert!(lines_50[0].contains("[mini]"));
        assert!(!lines_50[1].contains("│ D "));
        assert!(lines_50.iter().any(|l| l.contains("256.4M")));

        // Theme picker overlay
        app.monitor_theme_picker_open = true;
        let lines_picker = render_monitor_to_lines(&mut app, 100, 32);
        assert!(lines_picker.iter().any(|l| l.contains("themes")));
    }
}
