# M0 prototypes

Throwaway tests for the riskiest ideas. Run on 24 December 2026 on Windows 11 26H2 (build 26300), Intel UHD Graphics, 1920x1080 at 125%, one display.

| Question | Result | Decision |
|---|---|---|
| Does blur stay visible while inactive? | **Yes** with the host backdrop brush. Desktop Acrylic turned solid grey | Use the host backdrop brush |
| Do clicks beside the dock reach the app behind? | **Yes**, 5 of 5 cases | Two windows: a click-through picture window, and a tight invisible input window |
| Does the hidden taskbar slide over the dock? | **Only at the last pixel row.** Never when the input window reaches the screen edge | Extend the input window to the edge. The taskbar still opens elsewhere along the edge |
| Idle memory of an empty window with drawing | **4.3 MB** drawing in software (WARP), **31.8 MB** through the Intel driver. 0 ms CPU in 12 s for both | Draw icons and text with WARP. The compositor still animates on the GPU |
| Can assistive tools read custom-drawn controls? | **Yes.** A UI Automation client found, named and pressed both buttons. Not yet tried with Narrator itself | Use AccessKit |
| Does it all work inside an MSIX package? | **Yes.** The M2 build passed all 57 desktop checks as a locally registered package. Four failed on the first run and passed on the repeat, probably because the mouse was in use | MSIX is workable. Store certification is still untested |

Run with `cargo run --release -- blur` (or `clicks`, `taskbar`, `memory`, `memory warp`, `a11y`). `clicks` and `taskbar` move the mouse pointer.
