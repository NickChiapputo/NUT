#!/usr/bin/env python3
import argparse
import json
from pathlib import Path
import tkinter as tk
from tkinter import ttk
import numpy as np

import matplotlib.pyplot as plt
from matplotlib.backends.backend_tkagg import FigureCanvasTkAgg
from matplotlib.patches import FancyBboxPatch
from matplotlib.transforms import IdentityTransform

PANEL_BG = "#11161d"   # Figure background
CONTROL_BG = PANEL_BG
SUBPLOT_BG = "#131a2f"
SUBPLOT_TEXT = "#2974d0" # Subplot titles
THROTTLE_SUBPLOT_BG ="#111c1f"
THROTTLE_SUBPLOT_TEXT = "#1b7a4a"
BRAKE_SUBPLOT_BG = "#24111b"
BRAKE_SUBPLOT_TEXT = "#ff2614"
TEXT = "#d6dde5"
MUTED = "#aeb8c4"
BORDER = "#39424e"
ACCENT = "#ffdb5a"
TRACE_COLORS = ["#36c5f0", "#ffad42", "#43d19e", "#a78bfa", "#ff5c6c"]

TIRE_POSITIONS = ["FL", "FR", "RL", "RR"]

def load_session(path) -> dict:
    with path.open("r", encoding="utf-8") as f:
        data = json.load(f)

    stints = data.get("stints", [])
    if not isinstance(stints, list):
        raise ValueError(f"'stints' is not an array in {path}")

    records = []
    tire_compounds = []

    for stint_index, stint in enumerate(stints, start=1):
        stint_laps = stint.get("laps", [])
        if not isinstance(stint_laps, list):
            raise ValueError(f"'laps' is not an array in stint {stint_index} of {path}")

        compounds = stint.get("tire_compounds", [])
        if isinstance(compounds, list):
            tire_compounds.extend(compounds)

        for lap_index, lap in enumerate(stint_laps, start=1):
            telemetry = lap.get("telemetry", {})
            points = telemetry.get("points", [])

            if not points:
                continue

            # Convert speed from m/s to km/h.
            for point in points:
                speed = point.get("speed")
                if isinstance(speed, (int, float)):
                    point["speed"] = speed * 3.6

            lap_number = lap.get("lap_number", lap_index)
            records.append({
                "label": f"Stint {stint_index} — Lap {lap_number}",
                "time": lap.get("time"),
                "points": points,
            })

    if not records:
        raise ValueError(f"No telemetry laps found in {path}")

    return {
        "name": data.get("name", ""),
        "car": data.get("car", ""),
        "car_class": data.get("car_class", ""),
        "track_location": data.get("track_location", ""),
        "track_variation": data.get("track_variation", ""),
        "tire_compounds": tire_compounds,
        "laps": records,
    }


def get_channels(sessions):
    channels = set()

    for session in sessions.values():
        session_records = session["laps"]
        for record in session_records:
            for point in record["points"]:
                for key, value in point.items():
                    if isinstance(value, (int, float)) and not isinstance(value, bool):
                        channels.add(key)
                    elif isinstance(value, list):
                        for i in range(len(value)):
                            position = TIRE_POSITIONS[i] if i < len(TIRE_POSITIONS) else str(i)
                            channels.add(f"{key}[{position}]")

    return sorted(channels)


def get_series(points, channel):
    if "[" in channel and channel.endswith("]"):
        key, position = channel.rsplit("[", 1)
        position = position[:-1]

        if position in TIRE_POSITIONS:
            index = TIRE_POSITIONS.index(position)
        else:
            index = int(position)

        values = [
            p[key][index]
            if isinstance(p.get(key), list) and len(p[key]) > index
            else None
            for p in points
        ]
    else:
        values = [p.get(channel) for p in points]

    distances = [p.get("lap_distance", 0.0) for p in points]
    return distances, values


def get_time_delta(points1, points2):
    """Return lap2.time - lap1.time at shared lap-distance positions."""
    def sorted_xy(points):
        pairs = sorted(
            (p["lap_distance"], p["time"])
            for p in points
            if isinstance(p.get("lap_distance"), (int, float))
            and isinstance(p.get("time"), (int, float))
        )
        if not pairs:
            return np.array([]), np.array([])

        x, y = zip(*pairs)
        return np.asarray(x), np.asarray(y)

    x1, t1 = sorted_xy(points1)
    x2, t2 = sorted_xy(points2)

    if len(x1) < 2 or len(x2) < 2:
        return np.array([]), np.array([])

    # Compare only where both laps have distance coverage.
    start = max(x1[0], x2[0])
    end = min(x1[-1], x2[-1])
    mask = (x1 >= start) & (x1 <= end)
    distance = x1[mask]

    if len(distance) == 0:
        return np.array([]), np.array([])

    lap1_time = t1[mask]
    lap2_time = np.interp(distance, x2, t2)
    return distance, lap2_time - lap1_time


def value_at_x(line, x):
    xs = np.asarray(line.get_xdata(), dtype=float)
    ys = np.asarray(line.get_ydata(), dtype=float)

    valid = np.isfinite(xs) & np.isfinite(ys)
    xs, ys = xs[valid], ys[valid]

    if len(xs) == 0 or x < xs.min() or x > xs.max():
        return None

    order = np.argsort(xs)
    return float(np.interp(x, xs[order], ys[order]))


def main():
    parser = argparse.ArgumentParser(
        description="Compare telemetry channels from two lap JSON files."
    )
    parser.add_argument("folder", help="Folder containing lap JSON files")
    args = parser.parse_args()

    files = sorted(Path(args.folder).glob("*.json"))
    if not files:
        raise SystemExit("No session JSON files found in the folder.")

    sessions = {}
    for path in files:
        try:
            sessions[path.name] = load_session(path)
        except (OSError, json.JSONDecodeError, ValueError) as exc:
            print(f"Skipping {path.name}: {exc}")

    session_names = list(sessions)
    if not session_names:
        raise SystemExit("Could not load any valid session files.")

    channels = get_channels(sessions)
    if not channels:
        raise SystemExit("No numeric telemetry channels found.")

    root = tk.Tk()
    root.title("Lap Telemetry Comparison")
    root.configure(bg=PANEL_BG)

    style = ttk.Style(root)
    style.theme_use("clam")  # Lets ttk widgets use custom colors

    style.configure("Main.TFrame", background=PANEL_BG)
    style.configure("Panel.TFrame", background=PANEL_BG)
    style.configure("Panel.TLabel", background=PANEL_BG, foreground=TEXT)
    style.configure(
        "Session.TLabelframe",
        background=PANEL_BG,
        bordercolor=BORDER,
        borderwidth=1,
        relief="solid",
    )
    style.configure(
        "Session.TLabelframe.Label",
        background=PANEL_BG,
        foreground=TEXT,
    )
    style.configure(
        "Panel.TButton",
        background=CONTROL_BG,
        foreground=TEXT,
        bordercolor=BORDER,
        padding=(8, 5),
    )
    style.map(
        "Panel.TButton",
        background=[("active", BORDER), ("pressed", ACCENT)],
        foreground=[("disabled", MUTED)],
    )
    style.configure(
        "Panel.TCombobox",
        fieldbackground=CONTROL_BG,
        background=CONTROL_BG,
        foreground=TEXT,
        arrowcolor=TEXT,
        bordercolor=BORDER,
    )
    style.map(
        "Panel.TCombobox",
        fieldbackground=[("readonly", CONTROL_BG)],
        foreground=[("readonly", TEXT)],
        selectbackground=[("readonly", CONTROL_BG)],
        selectforeground=[("readonly", TEXT)],
    )

    style.configure(
        "Comparison.TFrame",
        background=PANEL_BG,
        borderwidth=0,
        relief="flat",
    )

    main_frame = ttk.Frame(root, style="Main.TFrame")
    main_frame.pack(fill=tk.BOTH, expand=True)

    controls_panel = ttk.Frame(main_frame, padding=8, style="Panel.TFrame")
    controls_panel.grid(row=0, column=0, sticky="ns")

    plot_panel = ttk.Frame(main_frame)
    plot_panel.grid(row=0, column=1, sticky="nsew")

    comparison_panel = ttk.Frame(main_frame, padding=8, width=220, style="Panel.TFrame")
    comparison_panel.grid(row=0, column=2, sticky="ns", padx=(8, 8), pady=8)
    comparison_panel.grid_propagate(False)

    ttk.Label(
        comparison_panel,
        text="Selected Laps",
        style="Panel.TLabel",
    ).pack(anchor="w", pady=(0, 6))

    comparison_laps_list = tk.Text(
        comparison_panel,
        width=28,
        height=8,
        bg=CONTROL_BG,
        fg=TEXT,
        wrap=tk.WORD,
        borderwidth=0,
        highlightthickness=0,
        relief="flat",
        state=tk.DISABLED,
    )
    comparison_laps_list.pack(fill=tk.BOTH, expand=True)

    comparison_lap_items = {}
    visible_laps = [] # Each entry: (session_key, lap_index, record)

    def format_lap_time(seconds):
        minutes = int(seconds // 60)
        remaining_seconds = seconds - minutes * 60
        return f"{minutes:02d}:{remaining_seconds:06.3f}"
    def session_filter_description(session):
        return " | ".join(
            str(session[key])
            for key in filter_fields.values()
            if session.get(key) not in (None, "")
        )
    def sync_comparison_laps(*_):
        selected_rows = set(lap_listbox.curselection())
        visible_keys = {
            (session_key, lap_index)
            for session_key, lap_index, _ in visible_laps
        }
        selected_keys = {
            (visible_laps[row][0], visible_laps[row][1])
            for row in selected_rows
            if row < len(visible_laps)
        }

        # Remove deselected laps only among the currently visible rows.
        for key in visible_keys - selected_keys:
            comparison_lap_items.pop(key, None)

        for row in selected_rows:
            if row >= len(visible_laps):
                continue

            session_key, lap_index, record = visible_laps[row]
            driver = sessions[session_key].get("name", session_key)
            comparison_lap_items[(session_key, lap_index)] = (
                f"{driver} — {record['label']} ({record['time']})"
            )

        comparison_laps_list.configure(state=tk.NORMAL)
        comparison_laps_list.delete("1.0", tk.END)

        for session_key, lap_index in comparison_lap_items:
            session = sessions[session_key]
            record = session["laps"][lap_index]

            comparison_laps_list.insert(
                tk.END,
                f"{session_filter_description(session)} — "
                f"{format_lap_time(record['time'])}\n\n",
            )

        comparison_laps_list.configure(state=tk.DISABLED)



    main_frame.columnconfigure(1, weight=1)
    main_frame.rowconfigure(0, weight=1)

    filter_fields = {
        "Driver": "name",
        "Car": "car",
        "Car class": "car_class",
        "Track variation": "track_variation",
    }
    ALL_FILTER = "All"

    session_filter_vars = {}
    session_filter_boxes = {}

    session_filters_frame = ttk.Frame(controls_panel, style="Panel.TFrame")
    session_filters_frame.pack(fill=tk.X, pady=(0, 6))

    def filter_sessions(*_):
        lap_listbox.delete(0, tk.END)
        visible_laps.clear()

        for session_key, session in sessions.items():
            matches = all(
                session_filter_vars[label].get() == ALL_FILTER
                or str(session.get(key, "")) == session_filter_vars[label].get()
                for label, key in filter_fields.items()
            )
            if not matches:
                continue

        lap_entries = []

        for session_key, session in sessions.items():
            matches = all(
                session_filter_vars[label].get() == ALL_FILTER
                or str(session.get(key, "")) == session_filter_vars[label].get()
                for label, key in filter_fields.items()
            )
            if not matches:
                continue

            for lap_index, record in enumerate(session.get("laps", [])):
                lap_entries.append((session_key, lap_index, record))

        lap_entries.sort(
            key=lambda entry: (
                not isinstance(entry[2].get("time"), (int, float))
                or isinstance(entry[2].get("time"), bool),
                entry[2].get("time", float("inf"))
                if isinstance(entry[2].get("time"), (int, float))
                and not isinstance(entry[2].get("time"), bool)
                else float("inf"),
            )
        )

        visible_laps.clear()
        for session_key, lap_index, record in lap_entries:
            visible_laps.append((session_key, lap_index, record))
            session = sessions[session_key]

            row = lap_listbox.size()
            lap_listbox.insert(
                tk.END,
                f"{format_lap_time(record['time'])} — "
                f"{session_filter_description(session)}",
            )
            lap_listbox.itemconfig(
                row,
                foreground=TEXT,
                selectforeground=TEXT,
            )

        sync_comparison_laps()
        update_plots()

    for row, (label, key) in enumerate(filter_fields.items()):
        ttk.Label(
            session_filters_frame,
            text=label,
            style="Panel.TLabel",
        ).grid(row=row, column=0, sticky="w", padx=(0, 6), pady=2)

        var = tk.StringVar(value=ALL_FILTER)
        box = ttk.Combobox(
            session_filters_frame,
            textvariable=var,
            state="readonly",
            width=20,
        )
        box.grid(row=row, column=1, sticky="ew", pady=2)
        box.bind("<<ComboboxSelected>>", filter_sessions)

        session_filter_vars[label] = var
        session_filter_boxes[label] = box

    session_filters_frame.grid_columnconfigure(1, weight=1)

    def populate_session_filters():
        for label, key in filter_fields.items():
            print(f"Populating filters for {label}:{key}")
            values = {
                str(session[key])
                for session in sessions.values()
                if session.get(key) not in (None, "")
            }

            for session in sessions.values():
                print(f"  {key}: {session.get(key)}")

            options = [ALL_FILTER] + sorted(values, key=str.casefold)
            print(f"  {options}")
            session_filter_boxes[label]["values"] = options
            session_filter_vars[label].set(ALL_FILTER)

        filter_sessions()

    ttk.Label(controls_panel, text="Select laps", style="Panel.TLabel").pack(anchor="w", pady=(0, 2))

    lap_listbox = tk.Listbox(
        controls_panel,
        selectmode=tk.EXTENDED,
        exportselection=False,
        height=8,
        width=28,
    )
    lap_listbox.pack(fill=tk.X, pady=(0, 8))
    lap_listbox.configure(
        background=CONTROL_BG,
        foreground=TEXT,
        selectbackground=BORDER,
        highlightbackground=BORDER,
        highlightcolor=ACCENT,
        highlightthickness=1,
        relief="flat",
    )

    rows_frame = ttk.Frame(controls_panel, style="Panel.TFrame")
    rows_frame.pack(fill=tk.X)

    def refresh_plot_rows():
        for i, (row_frame, label, channel_box, remove_button) in enumerate(plot_rows):
            row_frame.grid(row=i, column=0, sticky="ew", pady=2)
            label.configure(text=f"Plot {i + 1}")
            remove_button.configure(
                command=lambda index=i: remove_plot_row(index),
                state="disabled" if len(plot_rows) == 1 else "normal",
            )

    def remove_plot_row(index):
        if len(plot_rows) <= 1:
            return

        row_frame, _, channel_box, _ = plot_rows.pop(index)
        plot_controls.remove(channel_box)
        row_frame.destroy()

        refresh_plot_rows()
        update_plots()

    def add_plot_row():
        row_frame = ttk.Frame(rows_frame, style="Panel.TFrame")
        label = ttk.Label(row_frame, text="", style="Panel.TLabel")
        label.pack(side=tk.LEFT, padx=(0, 4))

        channel_box = ttk.Combobox(
            row_frame,
            values=["Delta"] + channels,
            state="readonly",
            width=20,
            style="Panel.TCombobox",
        )
        channel_box.current(min(len(plot_controls), len(channels)))
        channel_box.pack(side=tk.LEFT, fill=tk.X, expand=True, padx=4)
        channel_box.bind("<<ComboboxSelected>>", update_plots)

        remove_button = ttk.Button(
            row_frame,
            text="Remove",
            style="Panel.TButton",
        )
        remove_button.pack(side=tk.RIGHT, padx=(4, 0))

        plot_rows.append((row_frame, label, channel_box, remove_button))
        plot_controls.append(channel_box)

        refresh_plot_rows()
        update_plots()
    ttk.Button(
        controls_panel,
        text="Add plot row",
        command=add_plot_row,
        style="Panel.TButton",
    ).pack(fill=tk.X, pady=(8, 0))

    plot_controls = []
    plot_rows = []

    fig = plt.Figure(figsize=(12, 6), facecolor=PANEL_BG)
    canvas = FigureCanvasTkAgg(fig, master=plot_panel)
    canvas.get_tk_widget().pack(fill=tk.BOTH, expand=True)
    fig.set_facecolor(PANEL_BG)
    canvas_widget = canvas.get_tk_widget()
    canvas_widget.configure(
        background=PANEL_BG,
        highlightthickness=0,
        borderwidth=0,
    )

    cursor_lines = []
    cursor_axes = []
    hover_readouts = []

    def on_mouse_move(event):
        over_plot = (
            event.inaxes is not None
            and any(event.inaxes is ax for ax in cursor_axes)
            and event.xdata is not None
        )

        if not over_plot:
            # Hide the shared cursor and all value readouts.
            for line in cursor_lines:
                line.set_visible(False)
            for row_readouts in hover_readouts:
                for _, annotation in row_readouts:
                    annotation.set_visible(False)
            canvas.draw_idle()
            return

        x = event.xdata

        # Shared vertical cursor.
        for line in cursor_lines:
            line.set_xdata([x, x])
            line.set_visible(True)

        # Read out each plotted series at this distance on every subplot.
        for row_index, (ax, row_readouts) in enumerate(zip(cursor_axes, hover_readouts)):
            x_min, x_max = ax.get_xlim()
            place_left = x > x_max - (x_max - x_min) * 0.12
            is_delta = plot_controls[row_index].get() == "Delta"

            visible_items = []
            for line, annotation in row_readouts:
                value = value_at_x(line, x)
                if value is not None:
                    visible_items.append((line, annotation, value))
                else:
                    annotation.set_visible(False)

            if not visible_items:
                continue

            # Use the first valid series' y-position as the top of the label stack.
            first_y_px = ax.transData.transform((x, visible_items[0][2]))[1]
            points_per_pixel = 72 / fig.dpi
            spacing_points = 14

            for index, (line, annotation, value) in enumerate(visible_items):
                annotation.xy = (x, value)
                annotation.set_text(f"{value:.3f}")

                horizontal_offset = -8 if place_left else 8

                if is_delta:
                    vertical_offset = 0
                else:
                    own_y_px = ax.transData.transform((x, value))[1]
                    target_y_px = first_y_px - index * spacing_points * fig.dpi / 72
                    vertical_offset = (target_y_px - own_y_px) * points_per_pixel

                annotation.set_position((horizontal_offset, vertical_offset))
                annotation.set_ha("right" if place_left else "left")
                annotation.set_visible(True)

        canvas.draw_idle()

    canvas.mpl_connect("motion_notify_event", on_mouse_move)


    def update_plots(*_):
        nonlocal cursor_lines, cursor_axes, hover_readouts

        def get_selected_laps():
            selected_laps = []

            for session_name, lap_index in comparison_lap_items:
                records = sessions.get(session_name, {}).get("laps", [])
                if lap_index < len(records):
                    selected_laps.append(records[lap_index])

            return selected_laps

        fig.clear()
        fig.set_facecolor(PANEL_BG)
        row_count = len(plot_controls)
        plot_axes = fig.subplots(row_count, 1, sharex=True, squeeze=False)[:, 0]

        normal_legend_row = 0
        if plot_controls[0].get() == "Delta" and len(plot_controls) > 1:
            normal_legend_row = 1

        selected_laps = get_selected_laps()

        grid_color = SUBPLOT_TEXT

        for row_index, (ax, channel_box) in enumerate(zip(plot_axes, plot_controls)):
            channel = channel_box.get()

            facecolor = SUBPLOT_BG
            edgecolor = SUBPLOT_TEXT
            if channel == "throttle":
                facecolor = THROTTLE_SUBPLOT_BG
                edgecolor = THROTTLE_SUBPLOT_TEXT
            elif channel == "brake":
                facecolor = BRAKE_SUBPLOT_BG
                edgecolor = BRAKE_SUBPLOT_TEXT

            ax.patch = FancyBboxPatch(
                (0, 0), 1, 1,
                boxstyle="round,pad=0,rounding_size=15",
                transform=IdentityTransform(),
                facecolor=facecolor,
                edgecolor=edgecolor,
                linewidth=1,
                zorder=-1,
            )

            if channel == "Delta":
                if len(selected_laps) >= 2:
                    first, second = selected_laps[0], selected_laps[1]
                    distance, delta = get_time_delta(first["points"], second["points"])

                    if len(distance):
                        ax.plot(
                            distance,
                            delta,
                            color="#a78bfa",
                            linewidth=1.7,
                            label=f"Delta ({second['label']} − {first['label']})",
                        )
                        ax.fill_between(
                            distance, delta, 0,
                            where=delta >= 0,
                            color="#ff5c6c",
                            alpha=0.22,
                            interpolate=True,
                        )
                        ax.fill_between(
                            distance, delta, 0,
                            where=delta < 0,
                            color="#43d19e",
                            alpha=0.22,
                            interpolate=True,
                        )
                        ax.axhline(0, color="#8793a2", linewidth=0.9, alpha=0.8)
                else:
                    ax.text(
                        0.5, 0.5,
                        "Select at least two laps for Delta",
                        transform=ax.transAxes,
                        ha="center",
                        color=TEXT,
                    )

                ax.set_ylabel("Time delta (s)")
            else:
                for i, record in enumerate(selected_laps):
                    distances, values = get_series(record["points"], channel)
                    color = TRACE_COLORS[i % len(TRACE_COLORS)]
                    if i == 0 and channel == "throttle":
                        color = THROTTLE_SUBPLOT_TEXT
                    elif i == 0 and channel == "brake":
                        color = BRAKE_SUBPLOT_TEXT
                    ax.plot(
                        distances,
                        values,
                        color=color,
                        linewidth=1.5,
                        label=record["label"],
                    )
                ax.set_ylabel("Speed (km/h)" if channel == "speed" else channel)

            ax.annotate(
                channel.upper(),
                xy=(0, 1),
                xycoords="axes fraction",
                xytext=(6, -5),
                textcoords="offset points",
                ha="left",
                va="top",
                color=edgecolor,
                fontsize=10,
                annotation_clip=False,
                zorder=20,
            )
            ax.grid(True, color=grid_color, linewidth=0.6, alpha=0.75)
            ax.tick_params(colors="#aeb8c4", labelsize=8)
            ax.xaxis.label.set_color(TEXT)
            ax.yaxis.label.set_color(TEXT)
            if (channel_box.get() == "Delta" or row_index == normal_legend_row) and ax.lines:
                ax.legend(
                    loc="upper right",
                    fontsize=8,
                    facecolor="#202a36",
                    edgecolor=BORDER,
                    labelcolor=TEXT,
                    framealpha=0.95,
                )

            for spine in ax.spines.values():
                spine.set_visible(False)

        hover_readouts = []

        for ax in plot_axes:
            series_lines = [
                line for line in ax.get_lines()
                if not line.get_label().startswith("_")
            ]

            row_readouts = []
            for line in series_lines:
                annotation = ax.annotate(
                    "",
                    xy=(0, 0),
                    xycoords="data",
                    xytext=(8, 0),
                    textcoords="offset points",
                    ha="left",
                    va="center",
                    color=line.get_color(),
                    fontsize=8,
                    family="monospace",
                    bbox=dict(
                        facecolor="#202a36",
                        edgecolor="none",
                        alpha=0.9,
                        pad=2,
                    ),
                    annotation_clip=True,
                    visible=False,
                    zorder=20,
                )
                row_readouts.append((line, annotation))
            hover_readouts.append(row_readouts)

        distances = [
            point["lap_distance"]
            for record in selected_laps
            for point in record["points"]
            if isinstance(point.get("lap_distance"), (int, float))
        ]

        if distances:
            plot_axes[-1].set_xlim(min(distances), max(distances))

        plot_axes[-1].set_xlabel("Lap distance")
        plot_axes[-1].xaxis.label.set_color(TEXT)
        fig.subplots_adjust(hspace=0.05)

        cursor_axes = list(plot_axes)
        cursor_lines = [
            ax.axvline(color="#f2f5f8", linewidth=1, alpha=0.8, visible=False)
            for ax in cursor_axes
        ]

        def update_rounded_bounds(event=None):
            changed = False

            for ax in plot_axes:
                bounds = ax.get_window_extent()
                new_bounds = (bounds.x0, bounds.y0, bounds.width, bounds.height)
                current_bounds = ax.patch.get_bbox().bounds

                if current_bounds != new_bounds:
                    ax.patch.set_bounds(*new_bounds)
                    changed = True

            if changed:
                canvas.draw_idle()

        canvas.mpl_connect("draw_event", update_rounded_bounds)

        def redraw_rounded_backgrounds(event=None):
            canvas.draw()
            update_rounded_bounds()
            canvas.draw()

        canvas.mpl_connect("resize_event", redraw_rounded_backgrounds)

        canvas.draw()  # Calculate subplot positions immediately.
        update_rounded_bounds()
        canvas.draw()  # Render the rounded backgrounds at those positions.

    def on_lap_selection_changed(*_):
        sync_comparison_laps()
        update_plots()
    def on_lap_click(event):
        row = lap_listbox.nearest(event.y)

        if row < 0 or row >= lap_listbox.size():
            return "break"

        if lap_listbox.selection_includes(row):
            lap_listbox.selection_clear(row)
        else:
            lap_listbox.selection_set(row)

        on_lap_selection_changed()
        return "break"
    lap_listbox.bind("<<ListboxSelect>>", on_lap_selection_changed)
    lap_listbox.bind("<Button-1>", on_lap_click)

    add_plot_row()
    populate_session_filters()
    root.mainloop()


if __name__ == "__main__":
    main()
