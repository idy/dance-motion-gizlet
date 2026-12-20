use motion::ffi;

fn main() {
    unsafe {
        ffi::SetConfigFlags(ffi::ConfigFlags::FLAG_WINDOW_RESIZABLE as u32);
        ffi::InitWindow(960, 640, c"Dance Motion Gizlet".as_ptr());
        ffi::SetExitKey(0);
        ffi::SetTargetFPS(60);
        while !ffi::WindowShouldClose() {
            ffi::BeginDrawing();
            ffi::ClearBackground(ffi::Color::new(11, 14, 29, 255));
            ffi::DrawText(c"Dance Motion Gizlet".as_ptr(), 48, 48, 36, ffi::Color::new(233, 239, 255, 255));
            ffi::DrawText(c"Prototype loading".as_ptr(), 52, 104, 20, ffi::Color::new(125, 235, 220, 255));
            ffi::EndDrawing();
        }
        ffi::CloseWindow();
    }
}
