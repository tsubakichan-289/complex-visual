# Complex Visual

A complex function visualizer.  
It maps the upper half-plane to the unit disk, then colors each point by
argument (hue) and magnitude (value).

## Run

```bash
cd /home/tsubaki/work/rs/complex-visual
cargo run
```

## Controls

- `1` : `eta(z)`
- `2` : `E4(z)`
- `3` : `E6(z)`
- `4` : `j(z)`
- `5` : Ford circles
- `6` : Custom function
- `R` : Reset transform
- `S` : Continuous rotation (SL(2,R))
- `T` : Continuous translation (SL(2,R))
- `Up / Down` : Zoom
- `Esc` : Quit
- Left-drag : Continuously update SL(2,R) transform (inverted in mode 5)

## Custom Function (Mode 6)

Type an expression at the terminal prompt `expr> ` and press Enter.  
History works with Up/Down, `Tab` completes, and `(` auto-inserts `()`.

Examples:

```
z^2 + 1
sin(z)
exp(z) / (z + 1)
eta(z)
theta3(z)
```

### Available Functions

- Basic: `sin`, `cos`, `tan`, `exp`, `log`, `sqrt`
- Hyperbolic: `sinh`, `cosh`, `tanh`
- Inverse trig: `asin`, `acos`, `atan`
- Conjugate: `conj`
- Special: `gamma`, `zeta`
- Modular: `eta`, `j`, `e2`, `e4`, `e6`, `lambda`, `theta2`, `theta3`, `theta4`
- Real-valued: `abs`, `arg`, `re`, `im`

### Constants and Variable

- Variable: `z`
- Constants: `i`, `pi`, `e`

## Visualization

- Argument → Hue
- Magnitude → Value

## Notes

- `gamma` / `zeta` / `theta` can look noisy near singularities or slow-convergence regions.
- The renderer switches to higher resolution when idle.
