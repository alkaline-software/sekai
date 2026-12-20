---
title: "The Northwind Field Guide: Running a Small Observatory"
subtitle: "Operations handbook, revision 7"
author:
  - name: Mireille Okonkwo-Larsen
    affiliation: Northwind Amateur Astronomy Club
  - name: Tobias "Toby" Ferreira
date: 2026-11-03
tags: [astronomy, operations, "how-to", 天文]
draft: false
version: 7.2
toc: true
params:
  latitude: 47.3769
  longitude: -122.4194
  dome: { diameter_m: 4.5, motorized: true }
description: >
  A folded block scalar that runs across
  two lines and should read as one paragraph.
notes: |
  A literal block scalar.
    Its indentation is kept.
---

# The Northwind Field Guide

Welcome to the operations handbook for the **Northwind Observatory**, a 4.5 m roll-off dome on a hill that is mostly fog. This guide covers opening the dome, aligning the mount, imaging, and closing up before the dew does it for you.

[TOC]

## 1. Before You Arrive

### 1.1 Check the sky

#### 1.1.1 Cloud cover

##### Reading the satellite loop

###### A note on the 15-minute delay

The infrared loop lags by about fifteen minutes. A clear patch on the loop may already be gone.

### 1.2 Pack list

1. Keys
   1. Gate key (blue tag)
   2. Dome key (red tag)
      - Spare is in the lockbox under the bench
      - Combination changes every **first Monday**
   3. Control room key
2. Power
   - Laptop charger
   - 12 V battery, charged
     1. Check the indicator shows three green lights
     2. If it shows one, swap with the spare
3. Clothing
   * Hat
   * Gloves with conductive fingertips
   + Thermos (this item uses a `+` marker on purpose)
4. Paperwork

   A list item with a second paragraph, separated by a blank line, which makes the list "loose".

   > And a quote inside the list item.

   ```sh
   # and a code block inside the list item
   ./scripts/preflight.sh --dome north
   ```

10. A list item numbered ten, to test number widths.
11. Eleven.

- [x] Battery charged
- [ ] Filter wheel cleaned
  - [x] L filter
  - [ ] Hα filter (still has a smudge)
  - [ ] O III
- [ ] Log sheet printed

### 1.3 A list that starts at 7

7. Seventh step
8. Eighth step
9. Ninth step

## 2. Equipment Table

| Item | Model | Aperture (mm) | Focal ratio | Notes |
|:-----|:-----:|--------------:|:-----------:|-------|
| Main scope | RC-10 Ritchey–Chrétien | 254 | f/8 | Collimated `2026-09-14` |
| Guide scope | 50 mm finder | 50 | f/4 | Uses `PHD2` with `--dither 3` |
| Camera | ZWO-like mono CMOS | – | – | Cooled to `-10 °C` |
| Filter wheel | 7 × 36 mm | – | – | Order: `L \| R \| G \| B \| Hα \| O III \| S II` |
| Mount | EQ-8 class | – | – | Payload limit **50 kg**, *do not exceed* |
| Pipe test | `a \| b` | 1\|2 | x | A cell with an escaped pipe: \| |
| Empty cells | | | | |
| Long cell | Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor incididunt ut labore et dolore magna aliqua, so that the column has to wrap or scroll. | 0 | 0 | ~~retired~~ |

A second table with no leading or trailing pipes:

Night | Target | Frames | Exposure
--- | --- | ---: | ---:
2026-10-01 | M31 | 120 | 180 s
2026-10-02 | NGC 7000 | 48 | 600 s
2026-10-05 | IC 1396 | 60 | 300 s

## 3. Software

Install the control stack. Inline code with backticks inside: ``Use `git` here``. A path: `C:\Program Files\Northwind\bin`. A long inline span: `cargo run --release -p dome-control -- --port /dev/tty.usbserial-A10K4ZQX --baud 115200 --log-level=trace`.

```rust
use std::time::{Duration, Instant};

/// Opens the roof unless the rain sensor trips.
pub fn open_roof(sensor: &impl RainSensor, motor: &mut Motor) -> Result<(), RoofError> {
    let start = Instant::now();
    while !motor.at_limit(Limit::Open) {
        if sensor.is_wet()? {
            motor.stop();
            return Err(RoofError::Rain { after: start.elapsed() });
        }
        motor.step(Direction::Open, 12)?;
        if start.elapsed() > Duration::from_secs(90) {
            return Err(RoofError::Timeout);
        }
    }
    Ok(())
}
```

```python
from dataclasses import dataclass
import numpy as np

@dataclass(frozen=True)
class Frame:
    exposure_s: float
    filter: str
    data: np.ndarray

def stack(frames: list[Frame], sigma: float = 3.0) -> np.ndarray:
    """Sigma-clipped mean of the frames."""
    cube = np.stack([f.data for f in frames])
    med = np.median(cube, axis=0)
    std = cube.std(axis=0)
    mask = np.abs(cube - med) < sigma * std
    return np.where(mask, cube, np.nan).mean(axis=0, where=mask)
```

```r
library(dplyr)
library(ggplot2)

seeing <- readr::read_csv("logs/seeing.csv") |>
  filter(!is.na(fwhm_arcsec)) |>
  mutate(night = as.Date(timestamp))

ggplot(seeing, aes(night, fwhm_arcsec)) +
  geom_point(alpha = 0.4) +
  geom_smooth(method = "loess", span = 0.3) +
  labs(x = NULL, y = "FWHM (″)")
```

```javascript
// Dome status widget
const status = await fetch("/api/dome").then((r) => r.json());
document.querySelector("#dome").textContent =
  status.open ? `Open since ${new Date(status.since).toLocaleTimeString()}` : "Closed";
```

```typescript
type Filter = "L" | "R" | "G" | "B" | "Ha" | "OIII" | "SII";
interface Exposure<F extends Filter = Filter> {
  filter: F;
  seconds: number;
  binning?: 1 | 2 | 4;
}
export const plan: ReadonlyArray<Exposure> = [{ filter: "Ha", seconds: 600 }];
```

```go
package main

import "fmt"

func main() {
	for i, f := range []string{"L", "R", "G", "B"} {
		fmt.Printf("%d\t%s\n", i, f)
	}
}
```

```c
#include <stdio.h>
int main(void) {
    double ra = 10.6847, dec = 41.2687; /* M31 */
    printf("RA %.4f  Dec %+.4f\n", ra, dec);
    return 0;
}
```

```sql
SELECT night, target, SUM(frames * exposure_s) / 3600.0 AS hours
FROM sessions
WHERE target LIKE 'NGC %' AND night >= DATE '2026-01-01'
GROUP BY night, target
HAVING hours > 2
ORDER BY hours DESC;
```

```bash
#!/usr/bin/env bash
set -euo pipefail
for f in raw/*.fits; do
  echo "calibrating ${f##*/}"
  siril-cli -s calibrate.ssf "$f" || exit 1
done
```

```json
{
  "dome": "north",
  "open": false,
  "sensors": { "rain": false, "wind_kph": 12.4, "humidity": 0.83 },
  "targets": ["M31", "NGC 7000", null]
}
```

```yaml
schedule:
  - target: M31
    start: "21:30"
    filters: [L, R, G, B]
  - target: IC 1396
    start: "01:15"
    filters: [Ha, OIII]
```

```toml
[mount]
port = "/dev/ttyUSB0"
baud = 9600
park = { alt = 0.0, az = 180.0 }
```

```html
<figure class="target">
  <img src="m31.jpg" alt="Andromeda galaxy" loading="lazy">
  <figcaption>M31, 4 h integration</figcaption>
</figure>
```

```css
.target figcaption { font: 600 0.9rem/1.4 "Inter", sans-serif; color: oklch(60% 0.1 250); }
```

```diff
- exposure: 180
+ exposure: 300
  gain: 100
```

```
A fenced block with no language at all.
    Indented text inside it stays put.
```

~~~markdown
A tilde fence that contains a backtick fence:

```python
print("nested")
```
~~~

````text
A four-backtick fence that contains three backticks:
```
still inside
```
````

    An indented code block (four spaces).
    Second line of it.

## 4. Quotes

> The sky is the daily bread of the eyes.
> (Ralph Waldo Emerson)
>
> > A nested quote, one level in.
> >
> > > And a third level, with **bold**, `code` and a [link](https://example.com).
>
> Back to the first level.
> - A list inside a quote
> - Second item
>
> ```text
> A code block inside a quote.
> ```

## 5. Footnotes

Light pollution is measured on the Bortle scale.[^bortle] Our site is Bortle 4 on a good night,[^good] and the dome was built in 2019.[^1]

[^bortle]: Named after John E. Bortle, who published it in *Sky & Telescope* in 2001.
[^good]: A good night is one without the stadium lights. Footnotes can hold more than one paragraph.

    This is the footnote's second paragraph, indented four spaces, with `code`.

[^1]: A numeric footnote label.

## 6. Mathematics

The plate scale is $s = 206.265\,\frac{p}{f}$ arcseconds per pixel, where $p$ is the pixel size in µm and $f$ the focal length in mm. A dollar amount that is not math: the filter cost \$249 and the wheel \$399.

Signal to noise for a star:

$$
\mathrm{SNR} = \frac{S\,t}{\sqrt{S\,t + n_{\text{pix}}\left(B\,t + D\,t + R^2\right)}}
$$

Inline math with a pipe: $|z| = \sqrt{a^2 + b^2}$, and with underscores that should not italicize: $x_1 + x_2 = y_{i,j}$.

$$\int_{-\infty}^{\infty} e^{-x^2}\,dx = \sqrt{\pi}$$

## 7. Links

- Inline: [the club site](https://northwind.example.org "Northwind home")
- Reference: [the seeing forecast][seeing], [the clear-sky chart][csc], and a collapsed reference [Stellarium][].
- Shortcut reference: [manual]
- Autolinks: <https://www.example.com/path?query=1&b=2#frag> and <ops@northwind.example.org>
- Bare URL (GFM extension): https://example.net/bare
- Relative file: [the code samples](../code/) and [a CSV](../data/)
- Heading anchor: [jump to Equipment](#2-equipment-table)
- Image: ![A landscape photo](../images/photo-landscape.jpg "Landscape")
- Image by reference: ![A photo with EXIF orientation 6][portrait]
- Linked image: [![thumbnail](../images/photo-landscape.jpg)](../images/photo-landscape.jpg)
- Link with parentheses in the URL: [Wikipedia](https://en.wikipedia.org/wiki/Bortle_scale_(astronomy))
- Link with angle brackets and spaces, to a file that does not exist: [missing](<../images/no such photo.jpg>)
- SVG image: ![flow field](../images/detailed-flow-field.svg)
- WebP image: ![lossy webp](../images/lossy.webp)
- A very tall image: ![tall screenshot](../images/tall-screenshot-600x12000.png)

[seeing]: https://seeing.example.com/forecast?lat=47.4&lon=-122.4
[csc]: https://clearsky.example.com/charts/Northwind.html 'Clear Sky Chart'
[Stellarium]: https://stellarium.org
[manual]: ../documents/
[portrait]: ../images/exif-orientation-6.jpg

## 8. HTML

Inline HTML: <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>P</kbd>, H<sub>2</sub>O, E = mc<sup>2</sup>, <mark>highlighted</mark>, <abbr title="Full width at half maximum">FWHM</abbr>, <span style="color: tomato">red text</span>, a<br>line break.

<div align="center">
  <img src="../images/photo-landscape.jpg" width="320" alt="Centered image">
  <p><em>A centered block of HTML.</em></p>
</div>

<!-- An HTML comment that should not render. -->

<table>
  <tr><th rowspan="2">Filter</th><th colspan="2">Exposure</th></tr>
  <tr><td>Bin 1</td><td>Bin 2</td></tr>
  <tr><td>Hα</td><td>600 s</td><td>300 s</td></tr>
</table>

## 9. Rules

Three asterisks:

***

Three dashes, after a blank line:

---

Underscores with spaces:

_ _ _

## 10. Emphasis edge cases

- *single asterisks* and _single underscores_
- **double asterisks** and __double underscores__
- ***bold italic*** and ___bold italic___ and **_mixed_** and *__mixed__*
- ~~strikethrough~~ and ~one tilde~
- snake_case_identifier should stay plain, as should 2*3*4
- intra**word**bold and intra*word*italic, but intra_word_underscore is plain
- **unclosed bold and *unclosed italic
- \*escaped asterisks\* and \_escaped underscores\_ and \`escaped backtick\`
- a * lone asterisk, and a ** lone pair
- **bold with `code` inside** and *italic with [a link](https://example.com)*
- Emphasis across
  a soft line break: *this starts here
  and ends here*.
- Hard line break with two trailing spaces  
  and with a backslash\
  and done.
- Entities: &copy; &amp; &lt;tag&gt; &nbsp;| &#x1F52D; &#169;
- Smart punctuation: "double quotes", 'single quotes', -- en, --- em, ...

Setext heading, level one
=========================

Setext heading, level two
-------------------------

## 11. Definition-style content

Term
: A definition list, which some renderers support.

Another term
: First definition.
: Second definition.

## 12. Closing up

1. Park the mount.
2. Close the roof. **Wait for the limit switch.**
3. Cap the scope.
4. Log the session in the binder *and* online.

That's it. Clear skies. 🔭
