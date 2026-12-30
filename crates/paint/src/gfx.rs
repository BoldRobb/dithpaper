//! What is shared by everything that is painted.
use crate::painter::{Painter, Shared};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use windows::core::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D11::ID3D11Device;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::*;
use windows_numerics::Matrix3x2;

pub struct Gfx {
    pub factory: ID2D1Factory1,
    pub dc: ID2D1DeviceContext,
    pub shared: Shared,
    /// Tells pictures on one graphics card from those on another.
    id: u64,
}
static NEXT: AtomicU64 = AtomicU64::new(1);

pub(crate) fn props(options: D2D1_BITMAP_OPTIONS, alpha: D2D1_ALPHA_MODE) -> D2D1_BITMAP_PROPERTIES1 {
    D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: alpha }, dpiX: 96.0, dpiY: 96.0, bitmapOptions: options, ..Default::default() }
}

impl Gfx {
    pub fn new(dev: &ID3D11Device) -> Result<Gfx> {
        unsafe {
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let device = factory.CreateDevice(&dev.cast::<IDXGIDevice>()?)?;
            let dc = device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            Ok(Gfx { shared: Shared::new(&factory)?, factory, dc, id: NEXT.fetch_add(1, Relaxed) })
        }
    }
    pub(crate) fn generation(&self) -> u64 {
        self.id
    }
    /// Paint on a surface, such as the back of a swap chain. `size` is in units of 1/96 inch.
    pub fn paint(&self, to: &IDXGISurface, scale: f32, size: (f32, f32), draw: impl FnOnce(&mut Painter)) -> Result<()> {
        unsafe {
            let b = self.dc.CreateBitmapFromDxgiSurface(to, Some(&props(D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_ALPHA_MODE_PREMULTIPLIED)))?;
            self.dc.SetTarget(&b);
            self.dc.BeginDraw();
            self.dc.Clear(None);
            let base = Matrix3x2 { M11: scale, M12: 0.0, M21: 0.0, M22: scale, M31: 0.0, M32: 0.0 };
            draw(&mut Painter::new(&self.dc, self, base, scale, size));
            let done = self.dc.EndDraw(None, None);
            self.dc.SetTarget(None);
            done
        }
    }
}
