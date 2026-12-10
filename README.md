# OpenMathWord

[Tiếng Việt](README.vi.md) | **English**

**Type math, physics and chemistry equations fast and drop them straight into Word.** Free, open source, for Windows and macOS.

Equations go into Word and PowerPoint as **native Word equations**: still editable inside Word, sharp in print, and safe to share without font problems or blurry images.

## Download

Get the latest version from the **[Releases](https://github.com/Nam088/open-math-word/releases)** page:

| Computer | File |
| --- | --- |
| macOS (Apple M1 or newer) | `OpenMathWord-…-macos-arm64.dmg` |
| Windows 10/11 (64 bit) | `OpenMathWord-…-windows-x64.exe` (or the portable `.zip`) |

**First launch on macOS:** the app is not notarized by Apple yet, so macOS blocks it. Right click OpenMathWord, choose **Open**, then **Open** again. If it is still blocked, go to **System Settings → Privacy & Security** and click **Open Anyway**.

**First launch on Windows:** if SmartScreen warns you, click **More info**, then **Run anyway**.

## Get started in one minute

1. Open Word and put the cursor where the equation should go.
2. Open OpenMathWord and build the equation: click the ribbon buttons, type straight into the 2D view, or type LaTeX in the box below it.
3. Click **Insert into Word** (or press **Ctrl+Enter**, **Cmd+Enter** on a Mac). Done.

To change an equation you already inserted: select it in Word and click **Read from Word**. When you are done, open the arrow next to **Insert into Word** and choose **Update selected equation**.

## What it does

### Math
* Fractions, roots, powers, subscripts, integrals, sums, limits, matrices, systems of equations, stretchy brackets… all one click away on **ten ribbon tabs**.
* **Edit right on the equation**, like writing by hand: click where you want to change something, press Tab to jump to the next box.
* **Multi line** equations with left, center or right alignment and **equation numbers** (1), (2)…
* **Graph plotting**, implicit functions included, and **variation tables**.
* Textbook quality type with the bundled STIX Two Math font, or Cambria Math and Times New Roman.

### Chemistry
* Quick chemical formulas with `\ce{...}`, for example `\ce{2H2 + O2 -> 2H2O}`: subscripts, charges, arrows and reaction conditions.
* **Redox equations** with "loses e / gains e" brackets joining the atoms: **Physics & Chem → Redox** tab.
* Long equations can wrap onto several lines (you can even paste `\begin{multline*} … \end{multline*}` from a LaTeX document).

### Physics
* **Plots over time**: type `x(t) = 4cos(2t + π/3)` and the axes become t and x. Comes with examples for harmonic and damped oscillation, alternating current and radioactive decay.
* **Circuit diagrams** (**Tools → Circuit** tab): drag resistors, lamps, batteries, switches, ammeters, voltmeters, capacitors and inductors onto a grid. Wires snap onto terminals and junction dots appear on their own. Six templates to start from. Click **Copy to paste into Word** and paste it into your document.

### Handy extras
* **Tabs**: work on several equations at once, each keeping its own content and view settings.
* **Right click** the editing area for every action: copy, paste, copy as LaTeX/MathML, insert into Word, alignment, numbering…
* **Template library** for equations you use often, and a **history** of what you inserted.
* **Convert old MathType equations** in `.docx` files into Word equations.
* Export to **SVG, PNG and PDF**. Works with **PowerPoint** too.
* Vietnamese and English interface, with light, dark and high contrast themes.

## Handy shortcuts

| Key | Action |
| --- | --- |
| Ctrl/Cmd+Enter | Insert the equation into Word |
| Ctrl/Cmd+Shift+C | Copy as a Word equation (OMML) |
| Ctrl/Cmd+T | New equation tab |
| Ctrl/Cmd+Z | Undo |
| Tab | Jump to the next empty box |
| `\` | Quick command, for example `\alpha`, `\frac` |
| Right click | Open the action menu |

In the circuit editor: **W** draws wires, **R** rotates, **Delete** deletes, **Esc** goes back to selecting.

## FAQ

**Nothing happens when I click "Insert into Word" on a Mac?**
The first time, macOS asks whether OpenMathWord may control Word. Click **OK**. If you declined, go to **System Settings → Privacy & Security → Automation** (and **Accessibility**) and turn the permission on for OpenMathWord.

**The status bar says "Disconnected · Word"?**
Open Word with a document. The app reconnects on its own.

**Can I still edit inserted equations in Word?**
Yes. They are native Word equations, not pictures. Circuit diagrams are the exception: they go in as images.

**Does it need the internet?**
No. Everything runs on your computer.

## Feedback and bug reports

Share ideas or report bugs on **[GitHub Issues](https://github.com/Nam088/open-math-word/issues)**. A screenshot and the LaTeX of the equation help a lot.

## For developers

Building from source, the architecture and running the tests are covered in [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).
