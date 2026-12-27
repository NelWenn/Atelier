//! Windows.UI.Composition: shared devices and each window's glass layer.

mod companion;
mod effects;
mod equalizer;

pub(in crate::bar) use companion::*;
use effects::*;
pub(crate) use effects::{HOST_BLUR, frost_brush, frost_opacity};
pub(in crate::bar) use equalizer::*;

use std::cell::Cell;

use std::time::{Duration, Instant};

use windows::Foundation::Numerics::{Matrix3x2, Vector2, Vector3};

use windows::Foundation::{IPropertyValue, PropertyValue, Size, TimeSpan};

use windows::Graphics::DirectX::{DirectXAlphaMode, DirectXPixelFormat};

use windows::Graphics::Effects::{IGraphicsEffect, IGraphicsEffect_Impl, IGraphicsEffectSource, IGraphicsEffectSource_Impl};

use windows::System::DispatcherQueueController;

use windows::UI::Color;

use windows::UI::Composition::Desktop::DesktopWindowTarget;

use windows::UI::Composition::*;

use windows::Win32::Foundation::{E_BOUNDS, E_INVALIDARG, HWND, POINT, RECT, SIZE};

use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT};

use windows::Win32::Graphics::Direct2D::*;

use windows::Win32::Graphics::Direct3D11::ID3D11Device;

use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC,
};

use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, DXGI_PRESENT, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG,
    DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGIDevice, IDXGIFactory2, IDXGIOutput, IDXGISurface,
    IDXGISwapChain1,
};

use windows::Win32::System::WinRT::Composition::*;

use windows::Win32::System::WinRT::Graphics::Direct2D::{
    GRAPHICS_EFFECT_PROPERTY_MAPPING, IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl,
};

use windows::Win32::System::WinRT::*;

use windows::core::{GUID, HSTRING, Interface, PCWSTR, Result, h, implement};

pub fn dispatcher_queue() -> Result<DispatcherQueueController> {
    let options = DispatcherQueueOptions {
        dwSize: size_of::<DispatcherQueueOptions>() as u32,
        threadType: DQTYPE_THREAD_CURRENT,
        apartmentType: DQTAT_COM_NONE,
    };
    unsafe { CreateDispatcherQueueController(options) }
}

pub struct Gfx {
    compositor: Compositor,
    pub factory: ID2D1Factory1,
    graphics: CompositionGraphicsDevice,
    frost: Option<CompositionEffectFactory>,
    d3d: ID3D11Device,
    d2d: ID2D1Device,
}

impl Gfx {
    pub fn new() -> Result<Gfx> {
        let compositor = Compositor::new()?;
        let d3d = crate::gfx::d3d_device()?;
        let factory: ID2D1Factory1 = unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
        let d2d = unsafe { factory.CreateDevice(&d3d.cast::<IDXGIDevice>()?)? };
        let graphics = unsafe { compositor.cast::<ICompositorInterop>()?.CreateGraphicsDevice(&d2d)? };
        let frost = saturation_factory(&compositor).ok();
        Ok(Gfx { compositor, factory, graphics, frost, d3d, d2d })
    }

    pub fn lost(&self) -> bool {
        unsafe { self.d3d.GetDeviceRemovedReason() }.is_err()
    }

    pub fn renew(&mut self) -> Result<()> {
        let d3d = crate::gfx::d3d_device()?;
        let d2d = unsafe { self.factory.CreateDevice(&d3d.cast::<IDXGIDevice>()?)? };
        unsafe { self.graphics.cast::<ICompositionGraphicsDeviceInterop>()?.SetRenderingDevice(&d2d)? };
        (self.d3d, self.d2d) = (d3d, d2d);
        Ok(())
    }

    fn default_frost(&self) -> Result<CompositionBrush> {
        let host = self.compositor.CreateHostBackdropBrush()?;
        if let Some(brush) = self.frost.as_ref().and_then(|f| f.CreateBrush().ok())
            && brush.SetSourceParameter(h!("source"), &host).is_ok()
        {
            return brush.cast();
        }
        host.cast()
    }

    pub fn frost_with(&self, blur: f32, saturation: f32) -> Result<CompositionBrush> {
        frost_brush(&self.compositor, blur, saturation)
    }
}

pub fn duration(ms: u32) -> TimeSpan {
    TimeSpan { duration: i64::from(ms) * 10_000 }
}

pub fn bezier(c: &Compositor, [x1, y1, x2, y2]: [f32; 4]) -> Result<CubicBezierEasingFunction> {
    c.CreateCubicBezierEasingFunction(Vector2::new(x1, y1), Vector2::new(x2, y2))
}

pub fn scalar_to(c: &Compositor, to: f32, ms: u32, curve: [f32; 4]) -> Result<ScalarKeyFrameAnimation> {
    let a = c.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrameWithEasingFunction(1.0, to, &bezier(c, curve)?)?;
    a.SetDuration(duration(ms))?;
    Ok(a)
}

pub fn vector3_to(c: &Compositor, to: Vector3, ms: u32, curve: [f32; 4]) -> Result<Vector3KeyFrameAnimation> {
    let a = c.CreateVector3KeyFrameAnimation()?;
    a.InsertKeyFrameWithEasingFunction(1.0, to, &bezier(c, curve)?)?;
    a.SetDuration(duration(ms))?;
    Ok(a)
}

struct Chain {
    swap: IDXGISwapChain1,
    ctx: ID2D1DeviceContext,
}

impl Chain {
    fn bind(&self) -> Result<()> {
        unsafe {
            let surface: IDXGISurface = self.swap.GetBuffer(0)?;
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            };
            let bitmap = self.ctx.CreateBitmapFromDxgiSurface(&surface, Some(&props))?;
            self.ctx.SetTarget(&bitmap);
        }
        Ok(())
    }
}

fn new_chain(gfx: &Gfx) -> Result<(Chain, CompositionSurfaceBrush)> {
    let desc = DXGI_SWAP_CHAIN_DESC1 {
        Width: 1,
        Height: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
        BufferCount: 3,
        SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
        AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
        ..Default::default()
    };
    unsafe {
        let swap = CreateDXGIFactory2::<IDXGIFactory2>(DXGI_CREATE_FACTORY_FLAGS(0))?.CreateSwapChainForComposition(
            &gfx.d3d,
            &desc,
            None::<&IDXGIOutput>,
        )?;
        let ctx = gfx.d2d.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
        let surface = gfx.compositor.cast::<ICompositorInterop>()?.CreateCompositionSurfaceForSwapChain(&swap)?;
        let brush = gfx.compositor.CreateSurfaceBrushWithSurface(&surface)?;
        brush.SetStretch(CompositionStretch::None)?;
        brush.SetHorizontalAlignmentRatio(0.0)?;
        brush.SetVerticalAlignmentRatio(0.0)?;
        let chain = Chain { swap, ctx };
        chain.bind()?;
        Ok((chain, brush))
    }
}

pub struct Layer {
    _target: DesktopWindowTarget,
    root: ContainerVisual,
    clip: CompositionRoundedRectangleGeometry,
    glass: [SpriteVisual; 2],
    content: SpriteVisual,
    tint: CompositionColorBrush,
    surface: CompositionDrawingSurface,
    chain: Option<Chain>,
    size: Cell<(i32, i32)>,
}

impl Layer {
    pub fn new(gfx: &Gfx, hwnd: HWND, topmost: bool) -> Result<Layer> {
        let c = &gfx.compositor;
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(hwnd, topmost)? };
        let root = c.CreateContainerVisual()?;
        let clip = c.CreateRoundedRectangleGeometry()?;
        root.SetClip(&c.CreateGeometricClipWithGeometry(&clip)?)?;

        let frost = c.CreateSpriteVisual()?;
        frost.SetBrush(&gfx.default_frost()?)?;
        let tint = c.CreateColorBrushWithColor(Color { A: 0, R: 0, G: 0, B: 0 })?;
        let tint_layer = c.CreateSpriteVisual()?;
        tint_layer.SetBrush(&tint)?;

        let surface = gfx.graphics.CreateDrawingSurface(
            Size { Width: 1.0, Height: 1.0 },
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            DirectXAlphaMode::Premultiplied,
        )?;
        let surface_brush = c.CreateSurfaceBrushWithSurface(&surface)?;
        surface_brush.SetStretch(CompositionStretch::None)?;
        surface_brush.SetHorizontalAlignmentRatio(0.0)?;
        surface_brush.SetVerticalAlignmentRatio(0.0)?;
        let content = c.CreateSpriteVisual()?;
        content.SetBrush(&surface_brush)?;

        let children = root.Children()?;
        for layer in [&frost, &tint_layer, &content] {
            children.InsertAtTop(layer)?;
        }
        target.SetRoot(&root)?;
        Ok(Layer { _target: target, root, clip, glass: [frost, tint_layer], content, tint, surface, chain: None, size: Cell::new((0, 0)) })
    }

    pub fn with_swap_chain(gfx: &Gfx, hwnd: HWND) -> Result<Layer> {
        let mut layer = Layer::new(gfx, hwnd, true)?;
        let (chain, brush) = new_chain(gfx)?;
        layer.content.SetBrush(&brush)?;
        layer.chain = Some(chain);
        Ok(layer)
    }

    pub fn renew(&mut self, gfx: &Gfx) -> Result<()> {
        if self.chain.is_none() {
            return Ok(());
        }
        self.chain = None;
        let (chain, brush) = new_chain(gfx)?;
        self.content.SetBrush(&brush)?;
        self.chain = Some(chain);
        let (w, h) = self.size.replace((0, 0));
        self.resize(w.max(1) as u32, h.max(1) as u32)
    }

    pub fn partial(&self) -> bool {
        self.chain.is_none()
    }

    pub fn set_frost(&self, brush: Option<&CompositionBrush>, opacity: f32) -> Result<()> {
        if let Some(b) = brush {
            self.glass[0].SetBrush(b)?;
        }
        self.glass[0].SetOpacity(opacity.clamp(0.0, 1.0))
    }

    pub fn set_tint(&self, c: D2D1_COLOR_F) -> Result<()> {
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        self.tint.SetColor(Color { A: byte(c.a), R: byte(c.r), G: byte(c.g), B: byte(c.b) })
    }

    pub fn resize(&self, width: u32, height: u32) -> Result<()> {
        let (w, h) = (width.clamp(1, i32::MAX as u32) as i32, height.clamp(1, i32::MAX as u32) as i32);
        if self.size.get() == (w, h) {
            return Ok(());
        }
        let size = Vector2::new(w as f32, h as f32);
        self.root.SetSize(size)?;
        self.content.SetSize(size)?;
        match &self.chain {
            Some(chain) => unsafe {
                chain.ctx.SetTarget(None::<&ID2D1Image>);
                chain.swap.ResizeBuffers(0, w as u32, h as u32, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?;
                chain.bind()?;
            },
            None => unsafe { self.surface.cast::<ICompositionDrawingSurfaceInterop>()?.Resize(SIZE { cx: w, cy: h })? },
        }
        self.size.set((w, h));
        Ok(())
    }

    pub fn set_shape(&self, x: f32, y: f32, w: f32, h: f32, radius: f32) -> Result<()> {
        let (w, h) = (w.max(0.0), h.max(0.0));
        self.clip.SetOffset(Vector2::new(x, y))?;
        self.clip.SetSize(Vector2::new(w, h))?;
        self.clip.SetCornerRadius(Vector2::new(radius.max(0.0), radius.max(0.0)))?;
        // A pixel of bleed under the clip: only its antialiased edge shapes the glass.
        for layer in &self.glass {
            layer.SetOffset(Vector3::new(x - 1.0, y - 1.0, 0.0))?;
            layer.SetSize(Vector2::new(w + 2.0, h + 2.0))?;
        }
        Ok(())
    }

    pub fn draw(&self, dpi: f32, dirty: Option<RECT>, paint: impl FnOnce(&ID2D1DeviceContext)) -> Result<()> {
        if let Some(chain) = &self.chain {
            unsafe {
                let ctx = &chain.ctx;
                ctx.SetDpi(dpi, dpi);
                ctx.BeginDraw();
                ctx.SetTransform(&Matrix3x2::identity());
                ctx.Clear(Some(&D2D1_COLOR_F::default()));
                paint(ctx);
                ctx.EndDraw(None, None)?;
                return chain.swap.Present(0, DXGI_PRESENT(0)).ok();
            }
        }
        let (w, h) = self.size.get();
        let Some(r) = update_rect(dirty, w, h) else { return Ok(()) };
        unsafe {
            let interop: ICompositionDrawingSurfaceInterop = self.surface.cast()?;
            let mut offset = POINT::default();
            let ctx: ID2D1DeviceContext = interop.BeginDraw(Some(&raw const r), &mut offset)?;
            ctx.SetDpi(dpi, dpi);
            let (dx, dy, clip) = placement(r, offset, dpi);
            ctx.SetTransform(&Matrix3x2::translation(dx, dy));
            ctx.PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_ALIASED);
            ctx.Clear(Some(&D2D1_COLOR_F::default()));
            paint(&ctx);
            ctx.PopAxisAlignedClip();
            interop.EndDraw()
        }
    }

    pub fn set_opacity(&self, a: f32) -> Result<()> {
        self.root.SetOpacity(a.clamp(0.0, 1.0))
    }

    pub fn root(&self) -> &ContainerVisual {
        &self.root
    }
}

fn update_rect(dirty: Option<RECT>, w: i32, h: i32) -> Option<RECT> {
    let d = dirty.unwrap_or(RECT { left: 0, top: 0, right: w, bottom: h });
    let r = RECT { left: d.left.max(0), top: d.top.max(0), right: d.right.min(w), bottom: d.bottom.min(h) };
    (r.left < r.right && r.top < r.bottom).then_some(r)
}

fn placement(r: RECT, offset: POINT, dpi: f32) -> (f32, f32, D2D_RECT_F) {
    let k = 96.0 / dpi;
    let clip = D2D_RECT_F { left: r.left as f32 * k, top: r.top as f32 * k, right: r.right as f32 * k, bottom: r.bottom as f32 * k };
    ((offset.x - r.left) as f32 * k, (offset.y - r.top) as f32 * k, clip)
}

const BAR_W: f32 = 2.4;

const BAR_GAP: f32 = 2.0;

const BAR_MAX: f32 = 15.0;

const ART_RADIUS: f32 = 0.22;

const SCRIM: Color = Color { A: 77, R: 0, G: 0, B: 0 };

const BAR_COLOR: Color = Color { A: 242, R: 255, G: 255, B: 255 };

const FADE_MS: u32 = 180;

const FADE_CURVE: [f32; 4] = [0.2, 0.8, 0.2, 1.0];

const STEP_CURVE: [f32; 4] = [0.65, 0.0, 0.35, 1.0];

const DANCE: [([f32; 8], u32); 4] = [
    ([0.38, 0.92, 0.55, 1.00, 0.30, 0.78, 0.46, 0.85], 1430),
    ([0.70, 0.35, 0.98, 0.52, 0.84, 0.26, 0.66, 0.44], 1770),
    ([0.50, 1.00, 0.28, 0.74, 0.52, 0.95, 0.34, 0.82], 1210),
    ([0.88, 0.42, 0.68, 0.24, 1.00, 0.58, 0.80, 0.36], 1610),
];

const STOP_AFTER: Duration = Duration::from_millis(FADE_MS as u64 + 120);

const BLEED: f32 = 1.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_rect_is_clamped_to_the_surface() {
        let r = |left, top, right, bottom| RECT { left, top, right, bottom };
        assert_eq!(update_rect(None, 300, 40), Some(r(0, 0, 300, 40)));
        assert_eq!(update_rect(Some(r(-5, -5, 20, 50)), 300, 40), Some(r(0, 0, 20, 40)));
        assert_eq!(update_rect(Some(r(250, 10, 400, 30)), 300, 40), Some(r(250, 10, 300, 30)));
        assert_eq!(update_rect(Some(r(10, 10, 10, 30)), 300, 40), None);
        assert_eq!(update_rect(Some(r(310, 0, 320, 40)), 300, 40), None);
        assert_eq!(update_rect(None, 0, 0), None);
    }

    #[test]
    fn window_origin_stays_put_wherever_the_atlas_puts_the_update() {
        let r = RECT { left: 30, top: 12, right: 90, bottom: 40 };
        let (dx, dy, clip) = placement(r, POINT { x: 500, y: 7 }, 144.0);
        let px = |dip: f32, d: f32| (dip + d) * 1.5;
        assert!((px(30.0 / 1.5, dx) - 500.0).abs() < 1e-3);
        assert!((px(12.0 / 1.5, dy) - 7.0).abs() < 1e-3);
        assert!((px(0.0, dx) - 470.0).abs() < 1e-3, "window's left edge, 30 px before the update");
        assert!((clip.left * 1.5 - 30.0).abs() < 1e-3 && (clip.bottom * 1.5 - 40.0).abs() < 1e-3);
    }

    #[test]
    fn bars_are_centred_on_the_art_and_alike() {
        for (size, scale) in [(28.0, 1.0), (42.0, 1.5), (56.0, 2.0), (35.0, 1.25)] {
            let l = bars_layout(size, scale);
            let right = l.left + (DANCE.len() - 1) as f32 * l.pitch + l.width;
            assert!((l.left - (size - right)).abs() < 1e-4, "centred across at {scale}");
            assert!((l.top - (size - (l.top + l.tallest))).abs() < 1e-4, "centred down at {scale}");
            assert_eq!(l.pitch, l.pitch.round());
            assert!(l.pitch > l.width, "bars never touch");
        }
    }

    #[test]
    fn the_dance_stays_in_range_and_out_of_step() {
        for (levels, ms) in DANCE {
            assert!(levels.iter().all(|&v| (0.22..=1.0).contains(&v)));
            assert!(levels.iter().any(|&v| v >= 0.95) && levels.iter().any(|&v| v <= 0.35), "uses the full range");
            assert!(levels.windows(2).all(|p| (p[0] - p[1]).abs() >= 0.15), "every step moves visibly");
            assert!(ms > 1000);
        }
        let mut lengths: Vec<u32> = DANCE.iter().map(|d| d.1).collect();
        lengths.sort();
        lengths.dedup();
        assert_eq!(lengths.len(), DANCE.len(), "loops of different lengths");
    }
}
