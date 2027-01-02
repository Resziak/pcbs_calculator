# What the app takes from the game

Read from `GameAssembly.dll` and the tables in `sharedassets0.assets` (checked 2026-11-29).
"Matches" means the result was compared with the game's own tables or with in-game readings.

## 3DMark

All in single precision, fractions dropped.

| Score | Formula | Checked |
|---|---|---|
| Graphics test fps | `a*core + b*memory + c`, separate figures for one and two cards | |
| Time Spy graphics | `328 / (1/test1 + 1/test2)`, at least 100 | Matches the tables' stock, overclocked and two-card scores |
| Time Spy CPU | `(a*cpu_mhz + b*channels + c*ram_mhz + d) * 298`, figures per memory generation | Matches the tables' CPU scores |
| Time Spy Extreme graphics | Time Spy graphics before rounding `/ 2.0653`, then `x` the card's "TSX Adjustment" | Code only |
| Time Spy Extreme CPU | `350000 / (a*stock_mhz + b*channels + c*ram_mhz + d)`; without figures, Time Spy CPU `x 0.46`. A CPU overclock does not count in the first case | Code only |
| Total | `1 / (0.15/cpu + 0.85/graphics)` | |
| Port Royal | `whole(fps) * 216 * 1.07`; two cards: fps `x 1.96` | Code only |
| Speedway | `fps * 100`; a second card adds nothing | Code only |

Not modelled: the game moves a score by 1% up or down for a very roomy case or a GPU over
100 °C, and divides the CPU score by 8 while the CPU is throttling.

## Cinebench

`multi = cpu_mhz * slope * (1 + latency bonus) * (1 + 0.15 * ram_mhz / 7000)`,
`single = multi * (1 - penalty)`; throttled: `/ 8` (not modelled). Matches four in-game results.

## Memory speed

XMP on: the stick's rated speed. XMP off: the lowest of rated, CPU default and board default.
With XMP either way the game picks the highest speed the board lists that is not above it
(the app does not round to the board's list).

## Overclocking

`x = (clock - stock) / (max * lottery + 1 - stock)`; `f = x` up to 1, three times as steep
above, a tenth as steep below stock.

- CPU voltage: `V + (Vmax - V) * f`, 0.05 V short is allowed.
- GPU voltage percent: `100 + increase * mean(f(core), f(memory))`.
- A part breaks above `Vmax * 1.1` (times its lottery).
- Memory: the code's rule was disproved in game (3800 MHz, 1.45 V crashed), so it is not used.

## Temperatures and airflow

The app's model is fitted to in-game readings on one open bench: load temperature
`x 1.4`, then the overclock factor. The code multiplies by an airflow factor

`(1.4 - 0.1*balance - 0.3*panels_off - 0.14*fan_output) * clamp(1 - fans/slots, 0.55, 1)`

and adds 0.75 °C per degree of case air above 35 °C. This is not used: it does not
reproduce the open-bench reading without assumptions, and fan slot counts are not in the
tables. **Predictions for closed cases stay unverified.**

## Power

Peak draw = CPU watts `x` heat factor + graphics watts `x` heat factor + board (30-50 W by
size) + memory (2-24 W per stick) + drives (HDD 7.5, SSD 3.1, M.2 5.1 W) + case fans. The PC
shuts down when live draw passes the supply's rating. Fans are not counted by the app, and
neither is the random instability of low-quality supplies.

## Parts

Rebuild `data/pcbs2/` and `crates/core/src/extra.json` after a game update:

```bash
CARGO_DOCKER_ARGS="-v /path/to/PCBS2_Data:/game:ro" scripts/cargo.sh \
  cargo run -p pcbs_core --example regenerate -- /game/sharedassets0.assets
```

Water-cooled graphics cards need a custom loop: besides the calculator, they are offered only
where a loop is asked for.

## Will It Run

`crates/core/src/software.json` is the program table in `sharedassets1.assets`: the CPU and
graphics scores are Time Spy scores at stock. The app asks a build to reach both, plus the card's
VRAM, the memory and the drive size. Names are the ones the game shows; how the game itself judges a pass was not read from the code.
Several programs: the highest of each need, disk space added up.

`crates/core/src/loop.json` holds the custom loop parts sold in the shop (`Water Cooling` and
`Water Coolants` tables); a radiator's size is its fan size times its slots. A loop build is a CPU
block, radiator, pump/reservoir and coolant; in Will It Run a graphics block comes only with the
pre-blocked cards. Tubing and fittings are not priced, and radiator cooling power is not weighed.

Build maker can also block air cards, boards and memory. `crates/core/src/blocks.json` is taken from
the "Can WaterCool" and "Pre Watercooled" columns of the `GPU`, `Motherboard` and `RAM` tables.
Not checked in game: that the "CPU VRM Waterblock" also cools the CPU, that a pre-watercooled board
still takes a CPU block, and that memory needs no separate heatsink with its block.

"RGB parts only" takes parts whose `Component Lighting` is `RGB`; lights of one fixed colour do not
count. It covers the case, cooler (or CPU block), motherboard, memory and graphics card, as few power
supplies and drives have lights. The lights of graphics, board and memory blocks are not read.
