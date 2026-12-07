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

def load_stint(path) -> dict:
    with path.open("r", encoding="utf-8") as f:
        data = json.load(f)

    stint = data.get("stint", {})
    stint_laps = stint.get("laps", [])
    if not isinstance(stint_laps, list):
        raise ValueError(f"'laps' is not an array in {path}")

    records = []
    for i, lap in enumerate(stint_laps):
        telemetry = lap.get("telemetry", {})
        points = telemetry.get("points", [])

        if not points:
            continue

        # convert speed from m/s to km/h
        for point in points:
            speed = point.get("speed")
            if isinstance(speed, (int, float)):
                point["speed"] = speed * 3.6

        lap_number = lap.get("lap_number", i + 1)
        label = f"Lap {lap_number}"
        records.append({
            "label": label,
            "time": lap.get("time"),
            "points": points
        })

    if not records:
        raise ValueError(f"No telemetry laps found in {path}")

    return {
        "name": stint.get("name", ""),
        "car": stint.get("car", ""),
        "car_class": stint.get("car_class", ""),
        "track_location": stint.get("track_location", ""),
        "track_variation": stint.get("track_variation", ""),
        "tire_compounds": stint.get("tire_compounds", []),
        "laps": records
    }


def get_channels(stints):
    channels = set()

    for stint in stints.values():
        stint_records = stint["laps"]
        for record in stint_records:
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
        raise SystemExit("No stint JSON files found in the folder.")

    stints = {}
    for path in files:
        try:
            stints[path.name] = load_stint(path)
        except (OSError, json.JSONDecodeError, ValueError) as exc:
            print(f"Skipping {path.name}: {exc}")

    stint_names = list(stints)
    if not stint_names:
        raise SystemExit("Could not load any valid stint files.")

    channels = get_channels(stints)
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
        "Stint.TLabelframe",
        background=PANEL_BG,
        bordercolor=BORDER,
        borderwidth=1,
        relief="solid",
    )
    style.configure(
        "Stint.TLabelframe.Label",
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

    def sync_comparison_laps(*_):
        stint_name = get_selected_stint_name()
        if stint_name is None:
            return

        records = stints[stint_name]["laps"]
        selected_indices = {
            i for i in lap_listbox.curselection()
            if i < len(records)
        }

        # Update this stint's entries while preserving entries from other stints.
        for key in list(comparison_lap_items):
            existing_stint, lap_index = key
            if existing_stint == stint_name and lap_index not in selected_indices:
                del comparison_lap_items[key]

        for lap_index in selected_indices:
            record = records[lap_index]
            key = (stint_name, lap_index)
            comparison_lap_items[key] = (
                f"{stint_name} — {record['label']} ({record['time']})"
            )

        comparison_laps_list.configure(state=tk.NORMAL)
        comparison_laps_list.delete("1.0", tk.END)

        for (stint, lap_index), _ in comparison_lap_items.items():
            record = stints[stint]["laps"][lap_index]
            comparison_laps_list.insert(
                tk.END,
                f"{stint}\n  {record['label']} ({record['time']})\n\n",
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

    stint_filter_vars = {}
    stint_filter_boxes = {}

    stint_filters_frame = ttk.Frame(controls_panel, style="Panel.TFrame")
    stint_filters_frame.pack(fill=tk.X, pady=(0, 6))

    def filter_stints(*_):
        stint_listbox.selection_clear(0, tk.END)
        stint_listbox.delete(0, tk.END)
        visible_stint_names.clear()

        for stint_key, stint in stints.items():
            if all(
                stint_filter_vars[label].get() == ALL_FILTER
                or str(stint.get(key, "")) == stint_filter_vars[label].get()
                for label, key in filter_fields.items()
            ):
                visible_stint_names.append(stint_key)
                stint_listbox.insert(tk.END, stint_key)


        lap_listbox.delete(0, tk.END)

    for row, (label, key) in enumerate(filter_fields.items()):
        ttk.Label(
            stint_filters_frame,
            text=label,
            style="Panel.TLabel",
        ).grid(row=row, column=0, sticky="w", padx=(0, 6), pady=2)

        var = tk.StringVar(value=ALL_FILTER)
        box = ttk.Combobox(
            stint_filters_frame,
            textvariable=var,
            state="readonly",
            width=20,
        )
        box.grid(row=row, column=1, sticky="ew", pady=2)
        box.bind("<<ComboboxSelected>>", filter_stints)

        stint_filter_vars[label] = var
        stint_filter_boxes[label] = box

    stint_filters_frame.grid_columnconfigure(1, weight=1)

    visible_stint_names = []

    def populate_stint_filters():
        for label, key in filter_fields.items():
            values = {
                str(stint[key])
                for stint in stints.values()
                if stint.get(key) not in (None, "")
            }

            options = [ALL_FILTER] + sorted(values, key=str.casefold)
            stint_filter_boxes[label]["values"] = options
            stint_filter_vars[label].set(ALL_FILTER)

        filter_stints()

    ttk.Label(controls_panel, text="Select stint", style="Panel.TLabel").pack(anchor="w", pady=(0, 2))
    stint_listbox = tk.Listbox(
        controls_panel,
        selectmode=tk.SINGLE,
        exportselection=False,
        height=5,
        width=28,
        background=CONTROL_BG,
        foreground=TEXT,
        selectbackground=BORDER,
        highlightbackground=BORDER,
        highlightcolor=ACCENT,
        highlightthickness=1,
        relief="flat",
    )
    stint_listbox.pack(fill=tk.X, pady=(0, 8))

    for i, name in enumerate(stint_names):
        stint_listbox.insert(tk.END, name)
        stint_listbox.itemconfig(i, foreground=TEXT, selectforeground=TEXT,)

    if stint_names:
        stint_listbox.selection_set(0)

    def get_selected_stint_name():
        selection = stint_listbox.curselection()
        return visible_stint_names[selection[0]] if selection else None

    stint_info = ttk.LabelFrame(
        controls_panel,
        text="Stint Info",
        style="Stint.TLabelframe"
    )
    stint_info.pack(fill="x", pady=(0, 2))
    stint_info_vars = {}
    stint_info_fields = [
        ("Driver", "name"),
        ("Car", "car"),
        ("Class", "car_class"),
        ("Track", "track_location"),
        ("Variant", "track_variation"),
        ("Tyres", "tire_compounds"),
    ]

    for row, (label, key) in enumerate(stint_info_fields):
        tk.Label(
            stint_info,
            text=label,
            bg=PANEL_BG,
            fg="#9aa6b2",
            anchor="w",
        ).grid(row=row, column=0, sticky="w", padx=(0, 12), pady=2)

        value_var = tk.StringVar(value="—")
        stint_info_vars[key] = value_var

        tk.Label(
            stint_info,
            textvariable=value_var,
            bg=PANEL_BG,
            fg=TEXT,
            anchor="w",
            justify="left",
            wraplength=190,
        ).grid(row=row, column=1, sticky="ew", pady=2)

    stint_info.grid_columnconfigure(1, weight=1)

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

            for stint_name, lap_index in comparison_lap_items:
                records = stints.get(stint_name, {}).get("laps", [])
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

    def display_stint_info(stint):
        for key, var in stint_info_vars.items():
            value = stint.get(key)

            if isinstance(value, (list, tuple)):
                value = ", ".join(map(str, value))

            var.set(str(value) if value not in (None, "") else "—")

    def populate_lap_list(*_):
        stint_name = get_selected_stint_name()
        if stint_name is None:
            return

        stint = stints[stint_name]
        display_stint_info(stint)
        records = stint["laps"]
        lap_listbox.delete(0, tk.END)

        valid_times = [
            (i, record["time"])
            for i, record in enumerate(records)
            if isinstance(record.get("time"), (int, float))
            and not isinstance(record.get("time"), bool)
        ]
        fastest_index = min(valid_times, key=lambda item: item[1])[0] if valid_times else None

        for i, record in enumerate(records):
            lap_listbox.insert(tk.END, f"{record['label']} ({record['time']})")
            text_color = "#7851a9" if i == fastest_index else TEXT
            lap_listbox.itemconfig(
                i,
                foreground=text_color,
                selectforeground=text_color,
            )

        saved_indices = [
            lap_index
            for saved_stint, lap_index in comparison_lap_items
            if saved_stint == stint_name and lap_index < lap_listbox.size()
        ]

        for lap_index in saved_indices:
            lap_listbox.selection_set(lap_index)

        sync_comparison_laps()
        update_plots()
    def on_lap_selection_changed(*_):
        sync_comparison_laps()
        update_plots()
    stint_listbox.bind("<<ListboxSelect>>", populate_lap_list)
    lap_listbox.bind("<<ListboxSelect>>", on_lap_selection_changed)

    add_plot_row()
    populate_stint_filters()
    root.mainloop()


if __name__ == "__main__":
    main()
