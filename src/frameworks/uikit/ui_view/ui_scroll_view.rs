/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0.
 * If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
#![allow(dead_code)]
//! `UIScrollView`.

pub mod ui_text_view;

use crate::abi::{GuestArg, GuestRet};
use crate::frameworks::core_graphics::{CGFloat, CGPoint, CGRect, CGSize};
use crate::frameworks::foundation::NSInteger;
use crate::mem::SafeRead;
use crate::objc::{
    id, impl_HostObject_with_superclass, msg, msg_class, msg_super, nil, objc_classes, ClassExports,
    NSZonePtr, SEL,
};

type UIScrollViewIndicatorStyle = NSInteger;
type UIScrollViewKeyboardDismissMode = NSInteger;

// UIScrollViewKeyboardDismissMode values
const UIScrollViewKeyboardDismissModeNone: NSInteger = 0;
const UIScrollViewKeyboardDismissModeOnDrag: NSInteger = 1;
const UIScrollViewKeyboardDismissModeInteractive: NSInteger = 2;

pub struct UIScrollViewHostObject {
    superclass: super::UIViewHostObject,
    /// UIScrollViewDelegate — weak reference
    delegate: id,
    scroll_enabled: bool,
    content_offset: CGPoint,
    content_size: CGSize,
    content_inset: UIEdgeInsets,
    shows_horizontal_scroll_indicator: bool,
    shows_vertical_scroll_indicator: bool,
    always_bounce_vertical: bool,
    always_bounce_horizontal: bool,
    bounces: bool,
    bounces_zoom: bool,
    delays_content_touches: bool,
    paging_enabled: bool,
    directional_lock_enabled: bool,
    minimum_zoom_scale: CGFloat,
    maximum_zoom_scale: CGFloat,
    zoom_scale: CGFloat,
    keyboard_dismiss_mode: UIScrollViewKeyboardDismissMode,
    deceleration_rate: CGFloat,
    decelerates: bool,
    scrolls_to_top: bool,
    can_cancel_content_touches: bool,
    /// `UIScrollViewIndicatorStyle` — specifies the look of the scroll
    /// indicators.
    indicator_style: UIScrollViewIndicatorStyle,
    is_dragging: bool,
    is_decelerating: bool,
    notifying_did_scroll: bool,
    snap_target: Option<CGPoint>,
    snap_timer: id,
    last_snap_time: Option<std::time::Instant>,
    indicators: [id; 2],
    indicator_parent_layer: id,
    indicator_frames: [Option<CGRect>; 2],
    indicator_visible: [bool; 2],
    indicator_applied_opacity: [f32; 2],
    indicator_timer: id,
    indicator_fade_timer: id,
    last_fade_time: Option<std::time::Instant>,
    indicator_opacity: f32,
}
impl_HostObject_with_superclass!(UIScrollViewHostObject);

#[derive(Copy, Clone, Debug, Default)]
#[repr(C, packed)]
struct UIEdgeInsets {
    top: CGFloat,
    left: CGFloat,
    bottom: CGFloat,
    right: CGFloat,
}
unsafe impl SafeRead for UIEdgeInsets {}
impl GuestRet for UIEdgeInsets {}
impl GuestArg for UIEdgeInsets {
    const REG_COUNT: usize = 4;
    fn from_regs(regs: &[u32]) -> Self {
        UIEdgeInsets {
            top: GuestArg::from_regs(&regs[0..1]),
            left: GuestArg::from_regs(&regs[1..2]),
            bottom: GuestArg::from_regs(&regs[2..3]),
            right: GuestArg::from_regs(&regs[3..4]),
        }
    }
    fn to_regs(self, regs: &mut [u32]) {
        GuestArg::to_regs(self.top, &mut regs[0..1]);
        GuestArg::to_regs(self.left, &mut regs[1..2]);
        GuestArg::to_regs(self.bottom, &mut regs[2..3]);
        GuestArg::to_regs(self.right, &mut regs[3..4]);
    }
}

impl Default for UIScrollViewHostObject {
    fn default() -> Self {
        UIScrollViewHostObject {
            superclass: Default::default(),
            delegate: nil,
            scroll_enabled: true,
            content_offset: CGPoint { x: 0.0, y: 0.0 },
            content_size: CGSize {
                width: 0.0,
                height: 0.0,
            },
            content_inset: UIEdgeInsets::default(),
            shows_horizontal_scroll_indicator: true,
            shows_vertical_scroll_indicator: true,
            always_bounce_vertical: false,
            always_bounce_horizontal: false,
            bounces: true,
            bounces_zoom: true,
            delays_content_touches: true,
            paging_enabled: false,
            directional_lock_enabled: false,
            minimum_zoom_scale: 1.0,
            maximum_zoom_scale: 1.0,
            zoom_scale: 1.0,
            keyboard_dismiss_mode: UIScrollViewKeyboardDismissModeNone,
            deceleration_rate: 0.998,
            decelerates: true,
            scrolls_to_top: true,
            can_cancel_content_touches: true,
            indicator_style: 0, // UIScrollViewIndicatorStyleDefault
            is_dragging: false,
            is_decelerating: false,
            notifying_did_scroll: false,
            snap_target: None,
            snap_timer: nil,
            last_snap_time: None,
            indicators: [nil; 2],
            indicator_parent_layer: nil,
            indicator_frames: [None, None],
            indicator_visible: [false, false],
            indicator_applied_opacity: [0.0, 0.0],
            indicator_timer: nil,
            indicator_fade_timer: nil,
            last_fade_time: None,
            indicator_opacity: 1.0,
        }
    }
}

fn detach_indicators(env: &mut crate::Environment, view: id) {
    let (layers, had_parent) = {
        let host = env.objc.borrow::<UIScrollViewHostObject>(view);
        (host.indicators, host.indicator_parent_layer != nil)
    };
    if !had_parent {
        return;
    }
    for layer in layers {
        if layer != nil {
            () = msg![env; layer removeFromSuperlayer];
        }
    }
    let host = env.objc.borrow_mut::<UIScrollViewHostObject>(view);
    host.indicator_parent_layer = nil;
    host.indicator_frames = [None, None];
    host.indicator_visible = [false, false];
}

fn update_indicators(env: &mut crate::Environment, view: id, visible: bool) {
    let superview: id = msg![env; view superview];
    if superview == nil {
        let (layers, prev_visible, prev_opacity) = {
            let host = env.objc.borrow::<UIScrollViewHostObject>(view);
            (
                host.indicators,
                host.indicator_visible,
                host.indicator_applied_opacity,
            )
        };
        for (axis, layer) in layers.into_iter().enumerate() {
            if layer != nil && (prev_visible[axis] || prev_opacity[axis] != 0.0) {
                () = msg![env; layer setHidden:true];
                () = msg![env; layer setOpacity:0.0f32];
                let host = env.objc.borrow_mut::<UIScrollViewHostObject>(view);
                host.indicator_visible[axis] = false;
                host.indicator_applied_opacity[axis] = 0.0;
            }
        }
        return;
    }

    let scroll_frame: CGRect = msg![env; view frame];
    let content: CGSize = msg![env; view contentSize];
    let (enabled, white, layers, prev_parent, prev_frames, prev_visible, prev_opacity, opacity) = {
        let host = env.objc.borrow::<UIScrollViewHostObject>(view);
        (
            [
                host.shows_horizontal_scroll_indicator,
                host.shows_vertical_scroll_indicator,
            ],
            host.indicator_style == 2,
            host.indicators,
            host.indicator_parent_layer,
            host.indicator_frames,
            host.indicator_visible,
            host.indicator_applied_opacity,
            host.indicator_opacity,
        )
    };
    let parent: id = msg![env; superview layer];
    let parent_changed = prev_parent != parent;
    if parent_changed {
        for layer in layers {
            if layer != nil {
                if prev_parent != nil {
                    () = msg![env; layer removeFromSuperlayer];
                }
                () = msg![env; parent addSublayer:layer];
            }
        }
        let host = env.objc.borrow_mut::<UIScrollViewHostObject>(view);
        host.indicator_parent_layer = parent;
        host.indicator_frames = [None, None];
    }

    for (axis, layer) in layers.into_iter().enumerate() {
        let content_offset = env.objc.borrow::<UIScrollViewHostObject>(view).content_offset;
        let (length, total, offset) = if axis == 0 {
            (scroll_frame.size.width, content.width, content_offset.x)
        } else {
            (scroll_frame.size.height, content.height, content_offset.y)
        };
        if !visible || !enabled[axis] || total <= length || length <= 12.0 {
            if layer != nil && (prev_visible[axis] || prev_opacity[axis] != 0.0) {
                () = msg![env; layer setHidden:true];
                () = msg![env; layer setOpacity:0.0f32];
                let host = env.objc.borrow_mut::<UIScrollViewHostObject>(view);
                host.indicator_visible[axis] = false;
                host.indicator_applied_opacity[axis] = 0.0;
            }
            continue;
        }
        let is_new = layer == nil;
        let layer = if is_new {
            let child: id = msg_class![env; CALayer layer];
            let gray = if white { 1.0f32 } else { 0.0f32 };
            let color: id = msg_class![env; UIColor colorWithWhite:gray alpha:0.55f32];
            let cg: id = msg![env; color CGColor];
            () = msg![env; child setBackgroundColor:cg];
            () = msg![env; child setCornerRadius:2.0f32];
            () = msg![env; parent addSublayer:child];
            let host = env.objc.borrow_mut::<UIScrollViewHostObject>(view);
            host.indicators[axis] = child;
            host.indicator_parent_layer = parent;
            child
        } else {
            layer
        };
        let track = length - 6.0;
        let size = (track * length / total).max(6.0);
        let progress = (offset / (total - length)).clamp(0.0, 1.0);
        let start = 3.0 + progress * (track - size);
        // Placed in superview.layer coordinates (NOT affected by self.bounds.origin).
        let frame = if axis == 0 {
            CGRect {
                origin: CGPoint {
                    x: scroll_frame.origin.x + start,
                    y: scroll_frame.origin.y + scroll_frame.size.height - 6.0,
                },
                size: CGSize {
                    width: size,
                    height: 4.0,
                },
            }
        } else {
            CGRect {
                origin: CGPoint {
                    x: scroll_frame.origin.x + scroll_frame.size.width - 6.0,
                    y: scroll_frame.origin.y + start,
                },
                size: CGSize {
                    width: 4.0,
                    height: size,
                },
            }
        };
        let frame_changed = match prev_frames[axis] {
            Some(prev) => {
                (prev.origin.x - frame.origin.x).abs() >= 0.25
                    || (prev.origin.y - frame.origin.y).abs() >= 0.25
                    || (prev.size.width - frame.size.width).abs() >= 0.25
                    || (prev.size.height - frame.size.height).abs() >= 0.25
            }
            None => true,
        };
        if is_new || parent_changed || frame_changed {
            () = msg![env; layer setFrame:frame];
            env.objc.borrow_mut::<UIScrollViewHostObject>(view).indicator_frames[axis] = Some(frame);
        }
        if is_new || !prev_visible[axis] {
            () = msg![env; layer setHidden:false];
            env.objc.borrow_mut::<UIScrollViewHostObject>(view).indicator_visible[axis] = true;
        }
        if is_new || (prev_opacity[axis] - opacity).abs() > 0.001 {
            () = msg![env; layer setOpacity:opacity];
            env.objc.borrow_mut::<UIScrollViewHostObject>(view).indicator_applied_opacity[axis] = opacity;
        }
    }
}

fn notify_delegate_did_scroll(env: &mut crate::Environment, this: id) {
    {
        let host = env.objc.borrow_mut::<UIScrollViewHostObject>(this);
        if host.notifying_did_scroll {
            return;
        }
        host.notifying_did_scroll = true;
    }
    let delegate: id = msg![env; this delegate];
    if delegate != nil {
        let sel: SEL = env
            .objc
            .register_host_selector("scrollViewDidScroll:".to_string(), &mut env.mem);
        let responds: bool = msg![env; delegate respondsToSelector:sel];
        if responds {
            () = msg![env; delegate scrollViewDidScroll:this];
        }
    }
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).notifying_did_scroll = false;
}

fn notify_delegate_end_decelerating(env: &mut crate::Environment, this: id) {
    let delegate: id = msg![env; this delegate];
    if delegate != nil {
        let sel: SEL = env.objc.register_host_selector(
            "scrollViewDidEndDecelerating:".to_string(),
            &mut env.mem,
        );
        let responds: bool = msg![env; delegate respondsToSelector:sel];
        if responds {
            () = msg![env; delegate scrollViewDidEndDecelerating:this];
        }
    }
}

fn cancel_snap(env: &mut crate::Environment, this: id) {
    let timer = {
        let host = env.objc.borrow_mut::<UIScrollViewHostObject>(this);
        host.snap_target = None;
        host.is_decelerating = false;
        host.last_snap_time = None;
        let t = host.snap_timer;
        host.snap_timer = nil;
        t
    };
    if timer != nil {
        () = msg![env; timer invalidate];
    }
}

fn cancel_indicator_timer(env: &mut crate::Environment, this: id) {
    let (timer, fade_timer) = {
        let host = env.objc.borrow_mut::<UIScrollViewHostObject>(this);
        let t = host.indicator_timer;
        host.indicator_timer = nil;
        let f = host.indicator_fade_timer;
        host.indicator_fade_timer = nil;
        host.last_fade_time = None;
        host.indicator_opacity = 1.0;
        (t, f)
    };
    if timer != nil {
        () = msg![env; timer invalidate];
    }
    if fade_timer != nil {
        () = msg![env; fade_timer invalidate];
    }
}

fn sync_bounds_to_content_offset(env: &mut crate::Environment, this: id) {
    let offset = env.objc.borrow::<UIScrollViewHostObject>(this).content_offset;
    let mut bounds: CGRect = msg![env; this bounds];
    if bounds.origin.x != offset.x || bounds.origin.y != offset.y {
        bounds.origin = offset;
        () = msg![env; this setBounds:bounds];
        () = msg![env; this setNeedsDisplay];
    }
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation UIScrollView: UIView

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::<UIScrollViewHostObject>::default();
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

// MARK: - Delegate

- (id)delegate {
    env.objc.borrow::<UIScrollViewHostObject>(this).delegate
}
- (())setDelegate:(id)delegate {
    // Weak reference — no retain.
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).delegate = delegate;
}

// MARK: - Content offset

- (CGPoint)contentOffset {
    env.objc.borrow::<UIScrollViewHostObject>(this).content_offset
}
- (())setContentOffset:(CGPoint)offset {
    let prev_offset = env.objc.borrow::<UIScrollViewHostObject>(this).content_offset;
    if offset == prev_offset {
        return;
    }
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).content_offset = offset;

    let mut bounds: CGRect = msg![env; this bounds];
    if bounds.origin != offset {
        bounds.origin = offset;
        () = msg![env; this setBounds:bounds];
    }
    let has_visible_indicator = {
        let host = env.objc.borrow::<UIScrollViewHostObject>(this);
        host.is_dragging
            || host.is_decelerating
            || host.indicator_timer != nil
            || host.indicator_fade_timer != nil
    };
    if has_visible_indicator {
        update_indicators(env, this, true);
    }
    () = msg![env; this setNeedsDisplay];
    notify_delegate_did_scroll(env, this);
}
- (())setContentOffset:(CGPoint)offset animated:(bool)_animated {
    msg![env; this setContentOffset:offset]
}

- (())setFrame:(CGRect)frame {
    () = msg_super![env; this setFrame:frame];
    sync_bounds_to_content_offset(env, this);
    let has_visible_indicator = {
        let host = env.objc.borrow::<UIScrollViewHostObject>(this);
        host.is_dragging
            || host.is_decelerating
            || host.indicator_timer != nil
            || host.indicator_fade_timer != nil
    };
    if has_visible_indicator {
        update_indicators(env, this, true);
    }
}

- (())layoutSubviews {
    () = msg_super![env; this layoutSubviews];
    sync_bounds_to_content_offset(env, this);
}

- (())willMoveToSuperview:(id)new_superview {
    detach_indicators(env, this);
    () = msg_super![env; this willMoveToSuperview:new_superview];
}

- (())didMoveToSuperview {
    () = msg_super![env; this didMoveToSuperview];
    sync_bounds_to_content_offset(env, this);
}

// MARK: - Content size & inset

- (CGSize)contentSize {
    env.objc.borrow::<UIScrollViewHostObject>(this).content_size
}
- (())setContentSize:(CGSize)size {
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).content_size = size;
}

- (UIEdgeInsets)contentInset {
    env.objc.borrow::<UIScrollViewHostObject>(this).content_inset
}
- (())setContentInset:(UIEdgeInsets)inset {
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).content_inset = inset;
}
- (CGFloat)contentInsetTop {
    env.objc.borrow::<UIScrollViewHostObject>(this).content_inset.top
}
- (())setContentInset:(CGFloat)top left:(CGFloat)left bottom:(CGFloat)bottom right:(CGFloat)right {
    let host = env.objc.borrow_mut::<UIScrollViewHostObject>(this);
    host.content_inset = UIEdgeInsets { top, left, bottom, right };
}

// MARK: - Scroll enable / bounces

- (bool)scrollEnabled {
    env.objc.borrow::<UIScrollViewHostObject>(this).scroll_enabled
}
- (bool)isScrollEnabled {
    env.objc.borrow::<UIScrollViewHostObject>(this).scroll_enabled
}
- (())setScrollEnabled:(bool)enabled {
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).scroll_enabled = enabled;
}

// MARK: - Touch handling properties

- (bool)canCancelContentTouches {
    env.objc.borrow::<UIScrollViewHostObject>(this).can_cancel_content_touches
}
- (())setCanCancelContentTouches:(bool)value {
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).can_cancel_content_touches = value;
}

// MARK: - Scroll to top

- (bool)scrollsToTop {
    env.objc.borrow::<UIScrollViewHostObject>(this).scrolls_to_top
}
- (())setScrollsToTop:(bool)value {
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).scrolls_to_top = value;
}

- (bool)bounces {
    env.objc.borrow::<UIScrollViewHostObject>(this).bounces
}
- (())setBounces:(bool)bounces {
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).bounces = bounces;
}

- (bool)bouncesZoom {
    env.objc.borrow::<UIScrollViewHostObject>(this).bounces_zoom
}
- (())setBouncesZoom:(bool)bounces {
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).bounces_zoom = bounces;
}

- (bool)alwaysBounceVertical {
    env.objc.borrow::<UIScrollViewHostObject>(this).always_bounce_vertical
}
- (())setAlwaysBounceVertical:(bool)value {
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).always_bounce_vertical = value;
}

- (bool)alwaysBounceHorizontal {
    env.objc.borrow::<UIScrollViewHostObject>(this).always_bounce_horizontal
}
- (())setAlwaysBounceHorizontal:(bool)value {
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).always_bounce_horizontal = value;
}

- (bool)delaysContentTouches {
    env.objc.borrow::<UIScrollViewHostObject>(this).delays_content_touches
}
- (())setDelaysContentTouches:(bool)value {
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).delays_content_touches = value;
}

// MARK: - Scroll indicators

- (bool)showsHorizontalScrollIndicator {
    env.objc.borrow::<UIScrollViewHostObject>(this).shows_horizontal_scroll_indicator
}
- (())setShowsHorizontalScrollIndicator:(bool)value {
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).shows_horizontal_scroll_indicator = value;
}

- (bool)showsVerticalScrollIndicator {
    env.objc.borrow::<UIScrollViewHostObject>(this).shows_vertical_scroll_indicator
}
- (())setShowsVerticalScrollIndicator:(bool)value {
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).shows_vertical_scroll_indicator = value;
}

- (UIScrollViewIndicatorStyle)indicatorStyle {
    env.objc.borrow::<UIScrollViewHostObject>(this).indicator_style
}
- (())setIndicatorStyle:(UIScrollViewIndicatorStyle)style {
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).indicator_style = style;
}

- (())flashScrollIndicators {
    cancel_indicator_timer(env, this);
    update_indicators(env, this, true);
    let sel = env
        .objc
        .register_host_selector("touchHLEHideIndicators:".to_string(), &mut env.mem);
    let timer: id = msg_class![env; NSTimer scheduledTimerWithTimeInterval:0.6
        target:this selector:sel userInfo:nil repeats:false];
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).indicator_timer = timer;
}
- (())touchHLEHideIndicators:(id)timer {
    let should_fade = {
        let host = env.objc.borrow_mut::<UIScrollViewHostObject>(this);
        if host.indicator_timer == timer {
            host.indicator_timer = nil;
            true
        } else {
            false
        }
    };
    if should_fade {
        let sel = env
            .objc
            .register_host_selector("touchHLEFadeIndicatorsStep:".to_string(), &mut env.mem);
        let fade_timer: id = msg_class![env; NSTimer scheduledTimerWithTimeInterval:0.01667
            target:this selector:sel userInfo:nil repeats:true];
        let host = env.objc.borrow_mut::<UIScrollViewHostObject>(this);
        host.indicator_fade_timer = fade_timer;
        host.last_fade_time = Some(std::time::Instant::now());
    }
}
- (())touchHLEFadeIndicatorsStep:(id)timer {
    let next_opacity = {
        let host = env.objc.borrow_mut::<UIScrollViewHostObject>(this);
        if host.indicator_fade_timer != timer {
            return;
        }
        let now = std::time::Instant::now();
        let dt = host
            .last_fade_time
            .map(|t| now.duration_since(t).as_secs_f32())
            .unwrap_or(0.016)
            .clamp(0.001, 0.05);
        host.last_fade_time = Some(now);
        let op = (host.indicator_opacity - dt * 3.0).max(0.0);
        host.indicator_opacity = op;
        op
    };
    if next_opacity <= 0.0 {
        cancel_indicator_timer(env, this);
        update_indicators(env, this, false);
    } else {
        let layers = env.objc.borrow::<UIScrollViewHostObject>(this).indicators;
        for (axis, layer) in layers.into_iter().enumerate() {
            if layer != nil {
                () = msg![env; layer setOpacity:next_opacity];
                env.objc.borrow_mut::<UIScrollViewHostObject>(this).indicator_applied_opacity[axis] = next_opacity;
            }
        }
    }
}

- (())touchHLESnapStep:(id)timer {
    let (target, current, factor, has_indicators) = {
        let host = env.objc.borrow_mut::<UIScrollViewHostObject>(this);
        if host.snap_timer != timer {
            return;
        }
        let now = std::time::Instant::now();
        let dt = host
            .last_snap_time
            .map(|t| now.duration_since(t).as_secs_f32())
            .unwrap_or(0.016)
            .clamp(0.001, 0.025);
        host.last_snap_time = Some(now);
        // custom-1.2.5 (step 30): Gentle glide curve (~14.7% at 60Hz, ~19% at
        // 45Hz) + 25ms dt cap so lifting your finger never jumps/snaps harshly
        // even after a brief frame hitch.
        let factor = 1.0 - (-15.5 * dt).exp();
        let has_ind =
            host.shows_horizontal_scroll_indicator || host.shows_vertical_scroll_indicator;
        (host.snap_target, host.content_offset, factor, has_ind)
    };
    let Some(target) = target else {
        cancel_snap(env, this);
        return;
    };

    let dx = target.x - current.x;
    let dy = target.y - current.y;

    if dx.abs() < 0.25 && dy.abs() < 0.25 {
        cancel_snap(env, this);
        () = msg![env; this setContentOffset:target];
        if has_indicators {
            () = msg![env; this flashScrollIndicators];
        }
        notify_delegate_end_decelerating(env, this);
    } else {
        crate::window::mark_scroll_active();
        let next = CGPoint {
            x: current.x + dx * factor,
            y: current.y + dy * factor,
        };
        () = msg![env; this setContentOffset:next];
    }
}

- (CGFloat)decelerationRate {
    env.objc.borrow::<UIScrollViewHostObject>(this).deceleration_rate
}
- (())setDecelerationRate:(CGFloat)rate {
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).deceleration_rate = rate;
}

// MARK: - Paging & locking

- (bool)isPagingEnabled {
    env.objc.borrow::<UIScrollViewHostObject>(this).paging_enabled
}
- (())setPagingEnabled:(bool)value {
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).paging_enabled = value;
}

- (bool)isDirectionalLockEnabled {
    env.objc.borrow::<UIScrollViewHostObject>(this).directional_lock_enabled
}
- (())setDirectionalLockEnabled:(bool)value {
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).directional_lock_enabled = value;
}

// MARK: - Zooming

- (CGFloat)minimumZoomScale {
    env.objc.borrow::<UIScrollViewHostObject>(this).minimum_zoom_scale
}
- (())setMinimumZoomScale:(CGFloat)scale {
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).minimum_zoom_scale = scale;
}

- (CGFloat)maximumZoomScale {
    env.objc.borrow::<UIScrollViewHostObject>(this).maximum_zoom_scale
}
- (())setMaximumZoomScale:(CGFloat)scale {
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).maximum_zoom_scale = scale;
}

- (CGFloat)zoomScale {
    env.objc.borrow::<UIScrollViewHostObject>(this).zoom_scale
}
- (())setZoomScale:(CGFloat)scale {
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).zoom_scale = scale;
}
- (())setZoomScale:(CGFloat)scale animated:(bool)_animated {
    msg![env; this setZoomScale:scale]
}
- (())zoomToRect:(CGRect)_rect animated:(bool)_animated {
    log!("TODO: UIScrollView zoomToRect:animated:");
}

// MARK: - Keyboard dismiss

- (UIScrollViewKeyboardDismissMode)keyboardDismissMode {
    env.objc.borrow::<UIScrollViewHostObject>(this).keyboard_dismiss_mode
}
- (())setKeyboardDismissMode:(UIScrollViewKeyboardDismissMode)mode {
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).keyboard_dismiss_mode = mode;
}

// MARK: - Scrolling to visible area

- (())scrollRectToVisible:(CGRect)rect animated:(bool)_animated {
    let offset: CGPoint = msg![env; this contentOffset];
    let bounds: CGRect = msg![env; this bounds];

    let mut new_x = offset.x;
    let mut new_y = offset.y;

    if rect.origin.x < offset.x {
        new_x = rect.origin.x;
    } else if rect.origin.x + rect.size.width > offset.x + bounds.size.width {
        new_x = rect.origin.x + rect.size.width - bounds.size.width;
    }

    if rect.origin.y < offset.y {
        new_y = rect.origin.y;
    } else if rect.origin.y + rect.size.height > offset.y + bounds.size.height {
        new_y = rect.origin.y + rect.size.height - bounds.size.height;
    }

    let new_offset = CGPoint { x: new_x, y: new_y };
    if new_offset.x != offset.x || new_offset.y != offset.y {
        msg![env; this setContentOffset:new_offset]
    }
}

// MARK: - State queries

- (bool)isDecelerating {
    env.objc.borrow::<UIScrollViewHostObject>(this).is_decelerating
}
- (bool)isDragging {
    env.objc.borrow::<UIScrollViewHostObject>(this).is_dragging
}
- (bool)isTracking {
    false
}
- (bool)isZooming {
    false
}
- (bool)isZoomBouncing {
    false
}

// MARK: - Touch handling

- (())touchesMoved:(id)touches withEvent:(id)_event {
    let scroll_enabled: bool = msg![env; this scrollEnabled];
    if !scroll_enabled {
        return;
    }

    cancel_snap(env, this);

    let touch_arr: id = msg![env; touches allObjects];
    let touch: id = msg![env; touch_arr objectAtIndex:0u32];
    let bounds: CGRect = msg![env; this bounds];

    let superview: id = msg![env; this superview];
    let ref_view = if superview != nil { superview } else { this };
    let prev_location: CGPoint = msg![env; touch previousLocationInView:ref_view];
    let new_location: CGPoint = msg![env; touch locationInView:ref_view];

    let delta_x = new_location.x - prev_location.x;
    let delta_y = new_location.y - prev_location.y;

    let offset: CGPoint = msg![env; this contentOffset];
    let content_size: CGSize = msg![env; this contentSize];

    let mut new_offset = CGPoint {
        x: offset.x - delta_x,
        y: offset.y - delta_y,
    };

    new_offset.y = new_offset
        .y
        .min((content_size.height - bounds.size.height).max(0.0))
        .max(0.0);
    new_offset.x = new_offset
        .x
        .min((content_size.width - bounds.size.width).max(0.0))
        .max(0.0);

    log_dbg!("UIScrollView content offset: old {:?}, new {:?}", offset, new_offset);

    if new_offset != offset {
        cancel_indicator_timer(env, this);
        {
            let host = env.objc.borrow_mut::<UIScrollViewHostObject>(this);
            host.is_dragging = true;
        }
        () = msg![env; this setContentOffset:new_offset];
    }
}

- (())touchesEnded:(id)_touches withEvent:(id)_event {
    let (has_indicators, is_decelerating) = {
        let host = env.objc.borrow::<UIScrollViewHostObject>(this);
        (host.indicators != [nil; 2], host.is_decelerating)
    };
    if has_indicators && !is_decelerating {
        () = msg![env; this flashScrollIndicators];
    }
    notify_delegate_end_decelerating(env, this);
}

- (())touchesCancelled:(id)_touches withEvent:(id)_event {
    cancel_indicator_timer(env, this);
    update_indicators(env, this, false);
    let delegate: id = msg![env; this delegate];
    if delegate != nil {
        let sel: SEL = env.objc.register_host_selector(
            "scrollViewDidEndScrollingAnimation:".to_string(),
            &mut env.mem,
        );
        let responds: bool = msg![env; delegate respondsToSelector:sel];
        if responds {
            () = msg![env; delegate scrollViewDidEndScrollingAnimation:this];
        }
    }
}

@end

};

pub fn handle_touch_move(env: &mut crate::Environment, this: id, touches: id, before: CGPoint) {
    let scroll_enabled: bool = msg![env; this scrollEnabled];
    if !scroll_enabled {
        return;
    }

    let current: CGPoint = msg![env; this contentOffset];
    // Skip if subclass/super touchesMoved: already scrolled this view.
    if current != before {
        return;
    }

    cancel_snap(env, this);

    let touch_arr: id = msg![env; touches allObjects];
    let count: u32 = msg![env; touch_arr count];
    if count == 0 {
        return;
    }
    let touch: id = msg![env; touch_arr objectAtIndex:0u32];
    let bounds: CGRect = msg![env; this bounds];

    let superview: id = msg![env; this superview];
    let ref_view = if superview != nil { superview } else { this };
    let prev_location: CGPoint = msg![env; touch previousLocationInView:ref_view];
    let new_location: CGPoint = msg![env; touch locationInView:ref_view];

    let delta_x = new_location.x - prev_location.x;
    let delta_y = new_location.y - prev_location.y;

    let content_size: CGSize = msg![env; this contentSize];
    let mut new_offset = CGPoint {
        x: current.x - delta_x,
        y: current.y - delta_y,
    };

    new_offset.y = new_offset
        .y
        .min((content_size.height - bounds.size.height).max(0.0))
        .max(0.0);
    new_offset.x = new_offset
        .x
        .min((content_size.width - bounds.size.width).max(0.0))
        .max(0.0);

    if new_offset != current {
        crate::window::mark_scroll_active();
        cancel_indicator_timer(env, this);
        {
            let host = env.objc.borrow_mut::<UIScrollViewHostObject>(this);
            host.is_dragging = true;
        }
        () = msg![env; this setContentOffset:new_offset];
    }
}

pub fn finish_touch(env: &mut crate::Environment, this: id) {
    let (paging_enabled, was_dragging, has_indicators) = {
        let host = env.objc.borrow_mut::<UIScrollViewHostObject>(this);
        let was_dragging = host.is_dragging;
        host.is_dragging = false;
        (host.paging_enabled, was_dragging, host.indicators != [nil; 2])
    };

    let offset: CGPoint = msg![env; this contentOffset];
    let bounds: CGRect = msg![env; this bounds];
    let content_size: CGSize = msg![env; this contentSize];

    let mut target = offset;
    if paging_enabled {
        let max_x = (content_size.width - bounds.size.width).max(0.0);
        let max_y = (content_size.height - bounds.size.height).max(0.0);

        if bounds.size.width > 0.0 && max_x > 0.0 {
            let page_x = (offset.x / bounds.size.width).round();
            target.x = (page_x * bounds.size.width).clamp(0.0, max_x);
        }
        if bounds.size.height > 0.0 && max_y > 0.0 {
            let page_y = (offset.y / bounds.size.height).round();
            target.y = (page_y * bounds.size.height).clamp(0.0, max_y);
        }
    }

    let did_snap = (target.x - offset.x).abs() >= 0.25 || (target.y - offset.y).abs() >= 0.25;
    if !did_snap && target != offset {
        () = msg![env; this setContentOffset:target];
    }

    if was_dragging || did_snap {
        let delegate: id = msg![env; this delegate];
        if delegate != nil {
            let sel_drag: SEL = env.objc.register_host_selector(
                "scrollViewDidEndDragging:willDecelerate:".to_string(),
                &mut env.mem,
            );
            let responds_drag: bool = msg![env; delegate respondsToSelector:sel_drag];
            if responds_drag {
                () = msg![env; delegate scrollViewDidEndDragging:this willDecelerate:did_snap];
            }
        }
    }

    if did_snap {
        cancel_snap(env, this);
        {
            let host = env.objc.borrow_mut::<UIScrollViewHostObject>(this);
            host.snap_target = Some(target);
            host.is_decelerating = true;
        }
        let sel: SEL = env
            .objc
            .register_host_selector("touchHLESnapStep:".to_string(), &mut env.mem);
        let timer: id = msg_class![env; NSTimer scheduledTimerWithTimeInterval:0.01667
            target:this selector:sel userInfo:nil repeats:true];
        let host = env.objc.borrow_mut::<UIScrollViewHostObject>(this);
        host.snap_timer = timer;
        host.last_snap_time = Some(std::time::Instant::now());
    } else if was_dragging {
        if has_indicators {
            () = msg![env; this flashScrollIndicators];
        }
        notify_delegate_end_decelerating(env, this);
    }
}
