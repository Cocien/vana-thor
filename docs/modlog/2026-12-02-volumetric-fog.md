## Volumetric fog: lamp halos and drifting ground mist (ours, 2026-12-02)

- Enhanced Graphics' Volumetric Fog (config `volumetric_fog`: 0 Off, the default, 1 Subtle, 2 Strong). Classic: the
  Enhanced Effects page, after Fog (Anti-aliasing moved to the Upscaling page, which had room; it is left out there on
  an adapter without Enhanced Graphics, as Neural Rendering is). Modern: Enhanced Graphics > Effects, after Fog. Weak
  adapters (GL / GLES, software) stay retail as for every Enhanced Graphics row. Retail's fog and the Height Fog row are
  left as they are; the two fog rows can be combined.
- render/volfog.rs, one pass in SceneFx after the height fog and before Light Shafts, marched at half size and brought
  up to full size by depth (each of the four nearest half-size results weighted by how close its pixel's view depth is,
  so nothing bleeds across a near edge; a pixel where all four are empty is discarded).
- Lamp halos: the in-scattering of an inverse-square light along the eye ray in closed form (atan), cut where the
  scene's depth ends and windowed to nothing at the halo's reach (0.8 of the light's range, 3 to 7 yalms), with a core
  softened by 0.8 yalm. The lamps are the zone's data lights (kind 0x47; every lamp in the four towns is one) and its
  lamp glows (meshes textured "light..."), merged within 1.5 yalms (a grid, so linear), read by the once-a-second lamp
  scan whatever Lighting is (client/lamps.rs halo_sources). A town lamp is about power 2 (intensity x its colour's
  brightness: San d'Oria's torches are 2.1). Only the 24 lamps nearest the eye count (at most 32 drawn while some fade
  out), fading with distance from 0.65 of the 48-yalm reach. Full at night, a fifth by day, thicker by half the
  weather's thickness and where the mist is.
- Drifting ground mist: 12 steps through the layer a yalm above our character's feet (followed over 0.5 s, so it
  does not swing with the camera's pitch or a lock-on target; zone-shot uses the camera target), only where the ray is inside it (4.6 layer heights above to 20 yalms below), out to 60 / 70 yalms. Density from a tiling
  32^3 value-noise volume (three octaves, made once) drifting at 0.4 yalm a second on a wind of the zone's own and
  rising through the noise at 0.08, so patches change shape as they go; patches sit over a thinner floor (0.35). Lit by
  retail's fog colour this frame and the sun or moon's forward-scattering lobe (as Height Fog). Thicker in fog weather
  (x3), rain and squalls (x1.8), thunderstorms (x2), thunder and cloud (x1.25); by day outside fog or rain it thins to
  half (the sun burns it off).
- Flash safety: a halo's brightness follows its lamp with a 1.5 s time constant (a lamp that strobes full / off every
  frame moves its halo under 0.03 a frame); lamps entering or leaving the nearest set ease in and out (one leaving falls at least 0.6 a second, faster while many fade out, the nearest
  set's halos are always drawn, and one fading out is left out only past 32 halos, as the faintest); halos fade while
  the camera turns faster than 0.4 rad/s (gone by 1.1; the turning followed rising over 0.3 s and falling over 0.5 s),
  since a halo swept across the screen passes over a pixel more than once a second; the weather eases (fog's x3 over 20 s), the
  setting over 1.5 s; the march's dither is fixed to the pixel.
  - render/volfog.rs `no_pixel_flashes` (the pass's own GPU frames, 160 x 90, 75 fps for 6 s, Strong in fog at night,
    12 lamps each full or off at random every frame, standing, walking 6 units a second, turning 1.6 and 3 rad/s, over
    the sky and over a wall, counted over dark, middling and bright grey): worst 0.33 WCAG 2.3.1 flashes a second per
    pixel on average and 4 changes in any one second (turning 1.6).
  - Real frames (zone-shot, 1600 x 900, 30 fps for 3 s, the halos faded by the turning as the client eases it, the
    mist's clock running; counted per pixel as above, Off against Strong):
    - Southern San d'Oria 22:00, the eye walking 16 yalms toward the auction house torches while it swings 0.6 rad
      each way at 0.45 Hz (up to 1.7 rad/s): pixels over one flash a second 48,361 Off, 17,751 Strong; 96 go over
      that were not (worst 1.33 a second) and 83 over three in some second that were not, all single pixels along
      roof and ground edges sweeping past, whose contrast the mist moves.
    - La Theine Plateau in fog at 07:00, the eye walking 13 yalms with the same swing: 459,729 Off, 224,878 Strong;
      none goes over either limit that was not.
- Cost (zone-shot FFXI_BENCH=1000, 1600 x 900, RTX 3060, which idles at 352 MHz through the bench, so every figure is
  slow; Height Fog Dense adds 0.040 ms measured the same way): Southern San d'Oria 22:00 off 0.158 ms, Subtle / Strong
  0.337 / 0.338 ms; La Theine in fog with 24 halos round the target off 0.241 ms, Subtle / Strong 0.434 / 0.439 ms.
- zone-shot: `FFXI_VOLUMETRIC_FOG=1|2`, in FFXI_WEATHER's weather (number or tag), the mist at FFXI_VOL_CLOCK seconds
  (37 by default) and the halos faded by FFXI_VOL_TURN (rad/s) for frame sequences; FFXI_BENCH draws 24 halos round the
  target (it has no lamp scan).
- Known limits: a halo is lit air with no shadow, so a lamp just behind a thin wall lights the air on the near side of
  it; halos centre on the data light, which some zones place a little out from or below the lamp's flame; no shafts
  of the sun inside the mist yet (the world shadow maps could give them).
