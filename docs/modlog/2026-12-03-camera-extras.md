## Camera extras: zoom by distance, lock, screen position, Change View swings behind (ours, 2026-12-03)

- Four extras in `render.set_camera` (client/camera.rs `Extras`), each off until a mod turns it on, so the game's
  camera, the keyboard and the controller stay retail's by default. The bundled Camera Range mod (1.1.0) shows them
  as settings, all off, and only while its own switch is on; off or unloaded it puts every one back.
- `zoom = "distance"`: the wheel and the zoom keys (0x4f / 0x50) scale the drawn eye's distance (State::dist, the
  mod distance the camera already had) instead of the focal (config 0x49): a notch 10 %, the keys exp(0.012) a tick,
  within 0.5 .. max_distance; both keys ease back to 1 (within max_distance) as retail's
  focal reset does. The focal and its config value
  are left alone. Retail's own zoom (FUN_1001ee60 section 3) runs when it is "game".
- `lock`: in the free branch's tick the look goes to the look target at once and the eye moves the same 3D step, so
  the camera neither lags (retail eases the look 1/4 a tick and reels the eye in only past 6), swings round nor tilts on
  slopes. Path mode is off while locked. Pulled in by a wall ((A)), the eye eases 1/8 a tick back to the distance it
  had before the pull along the view, 0.5 short of anything behind it (`lock_out`, State::lock_back); camera input,
  Home or the lock going off keep the distance it has then. The axes, Home, chase cam and the collision tail are unchanged.
- `offset_x` / `offset_y`: view() moves eye and look together by the offset times one screen height at the look's
  depth (2 tan(fov / 2) d), so the character keeps its place at any zoom (the axes from the view's up, a camera path's roll included); a ray from the drawn eye holds the move 0.2
  short of a wall. Eased a tenth a tick; out to none in first person, the lock-on camera, events and photo mode, and
  snapped off in the Mog House layout and garden. Camera paths (posed frames) are drawn as written.
- `view_reset`: key function 0x10 pressed on a controller (Input::device_press: the device's own bits, not the compact
  keyboard's that share the pad word) starts Home's swing behind (HOME_TICKS) instead of first person, in the free
  third-person camera only; in first person or locked on the button still toggles. The keyboard's key is unchanged.
