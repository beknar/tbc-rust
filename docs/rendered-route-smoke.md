# Rendered world route smoke

Run `tbc-client --world --route-smoke` on a machine with a working graphics
adapter and window system. This opt-in harness drives the normal client input
systems through enemy combat, loot pickup, an outward portal crossing, a
return and restart. It checks state persistence, the destination floor's section
marker and camera transform, and four renderer screenshots for color variation
and changes. The screenshots are checked in memory, not saved or shipped; this
is not pixel-by-pixel verification of the scene.

The route uses the prototype enemy with reduced health and no initial aggro,
a 480-by-360 window and a fixed 60 ms simulated frame. It is an automated
rendered correctness smoke, not a real-time performance measurement, human
playability test or Unreal parity test. It does not exercise consumable or
asset modes, multiple portal directions in the renderer, or actual devices
and platform packaging.

On the compute farm it can run under Xvfb with software Vulkan:

```text
xvfb-run -a tbc-client --world --route-smoke
```

Set a writable, private `XDG_RUNTIME_DIR` and select the available Vulkan ICD
if needed. The process exits nonzero on configuration, simulation, rendering
or timeout errors.
