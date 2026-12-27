//! Finite native smooth-min contour animations, not a per-frame render loop.
use crate::{Gfx, Glass, Shape};
use crate::glass::{span, ui_color};
use smooth_shapes::{rect, Rect};
use smooth_shapes::color::Palette;
use std::time::{Duration, Instant};
use windows_numerics::Vector3;
use windows::core::*;
use windows::Graphics::{IGeometrySource2D, IGeometrySource2D_Impl};
use windows::Win32::Foundation::E_NOTIMPL;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::System::WinRT::Graphics::Direct2D::{IGeometrySource2DInterop, IGeometrySource2DInterop_Impl};
use windows::UI::Composition::*;
use windows_numerics::Vector2;

// Documented GeometrySource2D interop, as used by Microsoft's HelloVectors.
// Composition owns the source and its D2D geometry for each native keyframe.
#[implement(IGeometrySource2D, IGeometrySource2DInterop)]
struct PathSource(ID2D1Geometry);
impl IGeometrySource2D_Impl for PathSource_Impl {}
impl IGeometrySource2DInterop_Impl for PathSource_Impl {
    fn GetGeometry(&self) -> Result<ID2D1Geometry> { Ok(self.0.clone()) }
    fn TryGetGeometryUsingFactory(&self, _: Ref<ID2D1Factory>) -> Result<ID2D1Geometry> {
        // The compositor asks for a fallback factory; our original geometry is
        // factory-affine, so let it use GetGeometry (the documented fallback).
        Err(E_NOTIMPL.into())
    }
}

const STEPS: usize = 36;
type Point = Vector2;

fn distance(shape: Shape, x: f32, y: f32) -> f32 {
    let r = shape.radius.max(0.0).min(shape.rect.w * 0.5).min(shape.rect.h * 0.5);
    let dx = (x - shape.rect.cx()).abs() - shape.rect.w * 0.5 + r;
    let dy = (y - shape.rect.cy()).abs() - shape.rect.h * 0.5 + r;
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r
}

fn field(a: Shape, b: Shape, k: f32, x: f32, y: f32) -> f32 {
    let (da, db) = (distance(a, x, y), distance(b, x, y));
    if k <= 0.0 {return da.min(db)}
    // Smooth-min, with a restrained spatial taper: wide, flat islands should
    // leave a central thread rather than simultaneously breaking a flat seam.
    let lo=a.rect.x.max(b.rect.x);
    let hi=a.rect.right().min(b.rect.right());
    let middle=(lo+hi)*0.5;
    let radius=((hi-lo)*0.35).max(8.0);
    let u=(x-middle)/radius;
    let k=k*(0.25+0.75*(-u*u).exp());
    let h = (k - (da - db).abs()).max(0.0);
    da.min(db) - if k > 0.0 { h * h / (4.0 * k) } else { 0.0 }
}

fn bisect(mut outside: f32, mut inside: f32, mut d: impl FnMut(f32) -> f32) -> f32 {
    for _ in 0..18 {
        let m = 0.5 * (outside + inside);
        if d(m) > 0.0 { outside = m; } else { inside = m; }
    }
    inside
}

fn probe(a: Shape, b: Shape, k: f32, y: f32) -> (f32, f32) {
    let (l, r) = (a.rect.cx().min(b.rect.cx()), a.rect.cx().max(b.rect.cx()));
    // The common horizontal interval is the neck's possible centre. For a
    // clamped owner/pop pair, only the two lobes and their overlap matter.
    let mid = (a.rect.x.max(b.rect.x) + a.rect.right().min(b.rect.right())) * 0.5;
    let mut best = (l, field(a,b,k,l,y));
    for x in [r, mid, (l+r)*0.5] {
        let v = field(a,b,k,x,y);
        if v < best.1 { best = (x,v); }
    }
    best
}

/// Both halves always have the same number of segments. During fusion their
/// neck endpoints coincide, so the closed fill figures share an internal edge;
/// the separate *open* outlines omit that edge. After separation the endpoints
/// collapse individually to the corresponding apex, with no stroke bridging the gap.
#[derive(Clone, Debug)]
pub struct Contours {
    pub top: Vec<Point>,
    pub bottom: Vec<Point>,
    pub attached: bool,
}

pub fn contours(a: Shape, b: Shape, k: f32) -> Contours {
    let (a,b) = if a.rect.cy() <= b.rect.cy() {(a,b)} else {(b,a)};
    let (minx, maxx) = (a.rect.x.min(b.rect.x)-k-1.0, a.rect.right().max(b.rect.right())+k+1.0);
    let (miny, maxy) = (a.rect.y.min(b.rect.y)-k-1.0, a.rect.bottom().max(b.rect.bottom())+k+1.0);
    let seam = ((a.rect.bottom()+b.rect.y)*0.5).clamp(a.rect.cy(),b.rect.cy());
    let fy = |y| probe(a,b,k,y).1;
    let attached = fy(seam) <= 0.0;
    let top_y = bisect(miny, a.rect.cy(), fy);
    let bot_y = bisect(maxy, b.rect.cy(), fy);
    let (top_end, bot_start) = if attached { (seam,seam) } else {
        (bisect(seam,a.rect.cy(),fy),bisect(seam,b.rect.cy(),fy))
    };
    let cross = |y| {
        let (x,v) = probe(a,b,k,y);
        if v > 0.0002 { return (x,x); }
        (bisect(minx,x,|q|field(a,b,k,q,y)),bisect(maxx,x,|q|field(a,b,k,q,y)))
    };
    let half = |from: f32,to: f32| {
        let mut left=Vec::with_capacity(STEPS+1);
        let mut right=Vec::with_capacity(STEPS+1);
        for i in 0..=STEPS {
            // Cosine-spaced rows preserve curved caps and the tiny neck.
            let t = (1.0-(std::f32::consts::PI*i as f32/STEPS as f32).cos())*0.5;
            let y = from+(to-from)*t;
            let (l,r)=cross(y);
            left.push(Point{X:l,Y:y});
            right.push(Point{X:r,Y:y});
        }
        left.extend(right.into_iter().rev());
        left
    };
    // Begin each open rim at its neck, around the outside to the other neck endpoint.
    Contours { top:half(top_end,top_y),bottom:half(bot_start,bot_y),attached }
}

fn native_path(gfx: &Gfx, c: &Contours, closed: bool) -> Result<CompositionPath> {
    let geo = unsafe {
        let geo=gfx.factory.CreatePathGeometry()?;
        let sink=geo.Open()?;
        sink.SetFillMode(D2D1_FILL_MODE_WINDING);
        for (i, points) in [&c.top,&c.bottom].into_iter().enumerate() {
            // Opposite traversal directions need opposite ordering for the two closed
            // fill figures to share winding rather than subtract where they meet.
            let p: Vec<_> = if i==0 {points.to_vec()} else {points.iter().rev().copied().collect()};
            sink.BeginFigure(p[0],if closed {D2D1_FIGURE_BEGIN_FILLED} else {D2D1_FIGURE_BEGIN_HOLLOW});
            sink.AddLines(&p[1..]);
            // A detached lobe has a full rim, including its flat near edge.
            // A fused lobe leaves its internal join un-stroked.
            if !closed { sink.AddLine(if c.attached {*p.last().unwrap()} else {p[0]}); }
            sink.EndFigure(if closed {D2D1_FIGURE_END_CLOSED} else {D2D1_FIGURE_END_OPEN});
        }
        sink.Close()?;
        geo
    };
    let source: IGeometrySource2D = PathSource(geo.cast()?).into();
    CompositionPath::Create(&source)
}


fn translate(c: &mut Contours, dx: f32, dy: f32) {
    for p in c.top.iter_mut().chain(c.bottom.iter_mut()) {
        p.X-=dx; p.Y-=dy;
    }
}

fn size(r: Rect) -> Vector2 { Vector2{X:r.w,Y:r.h} }
fn offset(r: Rect) -> Vector3 { Vector3{X:r.x,Y:r.y,Z:0.0} }

fn animation(gfx:&Gfx, frames:&[Contours], closed:bool, time:Duration)->Result<CompositionPathGeometry> {
    let c=&gfx.compositor;
    let a=c.CreatePathKeyFrameAnimation()?;
    a.SetDuration(span(time))?;
    let ease=c.CreateLinearEasingFunction()?;
    let first=native_path(gfx,&frames[0],closed)?;
    let geo=c.CreatePathGeometryWithPath(&first)?;
    a.InsertKeyFrameWithEasingFunction(0.0,&first,&ease)?;
    for (i,f) in frames.iter().enumerate().skip(1) {
        let path=native_path(gfx,f,closed)?;
        a.InsertKeyFrameWithEasingFunction(i as f32/(frames.len()-1) as f32,&path,&ease)?;
    }
    geo.StartAnimation(h!("Path"),&a)?;
    Ok(geo)
}

/// Temporary shared material, created only for a selected animation. Paths are
/// precomputed once and then evaluated by Windows Composition; cleanup restores
/// the original two visuals in a single scheduled callback.
pub struct Fusion {
    pub end: Instant,
    root: ContainerVisual,
    parent: ContainerVisual,
    hidden: Vec<(Visual,bool)>,
}
impl Drop for Fusion {
    fn drop(&mut self) {
        for (v,was) in self.hidden.drain(..) { let _=v.SetIsVisible(was); }
        let _=self.parent.Children().and_then(|kids|kids.Remove(&self.root));
    }
}
impl Fusion {
    /// Samples actual shape trajectories from the same native springs. Existing
    /// content stays above it, pinned and clipped by its unchanged geometry.
    pub fn new(gfx:&Gfx, parent:&ContainerVisual, owner:&Glass, popup:&Glass, pal:&Palette,
        scale:f32, canvas:(f32,f32), shadow_strength:f32, time:Duration, opening:bool) -> Result<Option<Self>> {
        if time.is_zero(){return Ok(None)}
        let now=Instant::now();
        let sample=|t:f32| {
            let when=now+time.mul_f32(t);
            (owner.shape(when),popup.shape(when))
        };
        // Paths stay local to the smallest animated bounds; never allocate a full-screen
        // intermediate. Only anchors with an overlapping horizontal interval are supported.
        let (a0,b0)=sample(0.);
        let (a1,b1)=sample(1.);
        let intersects_h=|a:Shape,b:Shape| a.rect.x.max(b.rect.x)<a.rect.right().min(b.rect.right());
        if !intersects_h(a0,b0)||!intersects_h(a1,b1) { return Ok(None); }
        let mut left=f32::INFINITY; let mut right=f32::NEG_INFINITY;
        let mut top=f32::INFINITY; let mut bottom=f32::NEG_INFINITY;
        let count=((time.as_secs_f32()*60.0).ceil() as usize).clamp(12,42);
        let mut frames=Vec::with_capacity(count+1);
        for i in 0..=count {
            let t=i as f32/count as f32;
            let (a,b)=sample(t);
            if !intersects_h(a,b) {return Ok(None)}
            // Begin/end at the exact original round-rectangle silhouette.
            let ramp=if opening {(t*9.0).min(1.0)*((1.0-t)*5.0).min(1.0)}
                     else {(t*5.0).min(1.0)*((1.0-t)*7.0).min(1.0)};
            let k=18.0*scale*ramp;
            let f=contours(a,b,k);
            for p in f.top.iter().chain(f.bottom.iter()) {
                left=left.min(p.X);right=right.max(p.X);top=top.min(p.Y);bottom=bottom.max(p.Y);
            }
            frames.push(f);
        }
        if !frames.iter().any(|f| f.attached) { return Ok(None) }
        let pad=36.0*scale;
        let r=rect((left-pad).max(0.0),(top-pad).max(0.0),
            (right+pad).min(canvas.0)-(left-pad).max(0.0),
            (bottom+pad).min(canvas.1)-(top-pad).max(0.0));
        if r.w<=0.0||r.h<=0.0 || r.w*r.h>canvas.0*canvas.1*0.55 {return Ok(None)}
        for f in &mut frames {translate(f,r.x,r.y)}
        let c=&gfx.compositor;
        let fill=animation(gfx,&frames,true,time)?;
        let rim=animation(gfx,&frames,false,time)?;
        let root=c.CreateContainerVisual()?;
        root.SetOffset(offset(r))?;
        root.SetSize(size(r))?;
        let layer=c.CreateLayerVisual()?;
        layer.SetSize(size(r))?;
        let shadow=c.CreateDropShadow()?;
        shadow.SetSourcePolicy(CompositionDropShadowSourcePolicy::InheritFromVisualContent)?;
        shadow.SetBlurRadius(17.0*scale)?;
        shadow.SetOffset(Vector3{X:0.,Y:4.5*scale,Z:0.})?;
        shadow.SetOpacity((shadow_strength*0.65).clamp(0.,1.))?;
        layer.SetShadow(&shadow)?;
        let body=c.CreateContainerVisual()?;
        body.SetSize(size(r))?;
        body.SetClip(&c.CreateGeometricClipWithGeometry(&fill)?)?;
        let backdrop=c.CreateSpriteVisual()?;
        let brush=owner.backdrop_brush()?;
        backdrop.SetBrush(&brush)?;
        backdrop.SetSize(Vector2{X:canvas.0,Y:canvas.1})?;
        backdrop.SetOffset(Vector3{X:-r.x,Y:-r.y,Z:0.})?;
        body.Children()?.InsertAtBottom(&backdrop)?;
        let tinted=c.CreateSpriteVisual()?;
        tinted.SetSize(size(r))?;
        let tint=c.CreateLinearGradientBrush()?;
        tint.SetStartPoint(Vector2{X:0.,Y:0.})?;
        tint.SetEndPoint(Vector2{X:0.,Y:1.})?;
        for (t,k) in [(0.,pal.tint.0),(1.,pal.tint.1)] {
            tint.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(t,ui_color(k))?)?;
        }
        tinted.SetBrush(&tint)?;
        body.Children()?.InsertAtTop(&tinted)?;
        layer.Children()?.InsertAtTop(&body)?;
        let line=c.CreateShapeVisual()?;
        line.SetSize(size(r))?;
        let outline=c.CreateSpriteShapeWithGeometry(&rim)?;
        outline.SetStrokeThickness(1.0)?;
        outline.SetStrokeBrush(&c.CreateColorBrushWithColor(ui_color(pal.rim.alpha(pal.rim.a*0.78)))?)?;
        line.Shapes()?.Append(&outline)?;
        layer.Children()?.InsertAtTop(&line)?;
        root.Children()?.InsertAtTop(&layer)?;
        // Keep the existing source/popup glyphs over this material. Guard restores
        // even when an interruption, style change, or destroyed panel cancels.
        parent.Children()?.InsertAtBottom(&root)?;
        let mut fusion=Self{end:Instant::now()+time,root,parent:parent.clone(),hidden:Vec::new()};
        for v in owner.material_visuals()?.into_iter().chain(popup.material_visuals()?) {
            let was=v.IsVisible()?;
            fusion.hidden.push((v.clone(),was));
            v.SetIsVisible(false)?;
        }
        Ok(Some(fusion))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use smooth_shapes::rect;
    #[test]
    fn neck_pinches_off_with_same_topology_on_both_screen_edges() {
        let a=Shape{rect:rect(100.,300.,160.,46.),radius:23.};
        for (offset,gap,attached) in [(-1.0,0.0,true),(-1.0,3.0,true),(-1.0,14.0,false),(1.0,0.0,true),(1.0,3.0,true),(1.0,14.0,false)] {
            let p=Shape{rect:rect(70.,if offset<0.0{a.rect.y-gap-130.0}else{a.rect.bottom()+gap},220.,130.),radius:22.};
            let c=contours(a,p,18.0);
            assert_eq!(c.attached,attached);
            assert_eq!(c.top.len(),2*(STEPS+1));
            assert_eq!(c.bottom.len(),c.top.len());
            assert!(c.top.iter().chain(&c.bottom).all(|p|p.X.is_finite()&&p.Y.is_finite()));
            if attached {
                assert!((c.top[0].X-c.bottom[0].X).abs()<0.01);
                assert!((c.top[0].Y-c.bottom[0].Y).abs()<0.01);
                assert!((c.top.last().unwrap().X-c.bottom.last().unwrap().X).abs()<0.01);
            } else {
                assert!(c.top[0].Y<c.bottom[0].Y);
            }
        }
    }
    pub(crate) fn native_path_topology_and_interop(gfx: &Gfx) -> Result<()> {
        {
            let a=Shape{rect:rect(100.,300.,160.,46.),radius:23.};
            let b=Shape{rect:rect(70.,80.,220.,205.),radius:22.};
            let connected=contours(a,a,18.0);
            let detached=contours(a,b,18.0);
            assert!(connected.attached && !detached.attached);
            assert_eq!(connected.top.len(), detached.top.len());
            let path=native_path(gfx,&connected,true)?;
            let end=native_path(gfx,&detached,true)?;
            let c=&gfx.compositor;
            let geo=c.CreatePathGeometryWithPath(&path)?;
            let anim=c.CreatePathKeyFrameAnimation()?;
            anim.SetDuration(crate::glass::span(std::time::Duration::from_millis(250)))?;
            anim.InsertKeyFrame(0.,&path)?;
            anim.InsertKeyFrame(1.,&end)?;
            geo.StartAnimation(h!("Path"),&anim)?;
            let _clip=c.CreateGeometricClipWithGeometry(&geo)?;
            let _rim=native_path(gfx,&connected,false)?;
        }
        Ok(())
    }

    pub(crate) fn native_skin_restores_both_materials(gfx: &std::rc::Rc<Gfx>) -> Result<()> {
        let c=&gfx.compositor;
        let parent=c.CreateContainerVisual()?;
        let a=Glass::new(gfx,(1280.0,800.0))?;
        let b=Glass::new(gfx,(1280.0,800.0))?;
        let palette=Palette::new(true,smooth_shapes::color::rgb(0x638fbb),0.66);
        let style=crate::GlassStyle::new(gfx,crate::Backdrop::Solid,1.0,0.6)?;
        a.style(&style,&palette)?;
        b.style(&style,&palette)?;
        a.move_to(Shape{rect:rect(100.,700.,160.,46.),radius:23.},None)?;
        a.show()?;
        let motion=smooth_motion::Motion{style:smooth_motion::Style::Fusion,..Default::default()};
        b.morph_from(a.target(),Shape{rect:rect(70.,450.,220.,240.),radius:22.},motion)?;
        let native=Fusion::new(gfx,&parent,&a,&b,&palette,1.0,(1280.,800.),0.6,Duration::from_millis(700),true)?.expect("native fusion supported for aligned owner");
        assert_eq!(native.hidden.len(),8);
        assert!(native.hidden.iter().all(|(v,_)|!v.IsVisible().unwrap()));
        drop(native);
        assert!(a.material_visuals()?.iter().all(|v|v.IsVisible().unwrap()));
        assert!(b.material_visuals()?.iter().all(|v|v.IsVisible().unwrap()));
        assert_eq!(parent.Children()?.Count()?,0);
        Ok(())
    }
}
