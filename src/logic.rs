//! 四个模块的纯计算逻辑：分力分解、板厚腐蚀余量、球扁钢等效角钢、线型坐标换算。
//!
//! 这里的函数全部与界面解耦，便于单独测试；界面只负责取值与展示。

// ==================== 通用数值工具 ====================

/// 按 Python 语义取整：round() 采用「银行家舍入」（.5 向偶数靠拢）
pub fn py_round(x: f64) -> f64 {
    let truncated = x.trunc();
    let frac = (x - truncated).abs();
    if (frac - 0.5).abs() < 1e-9 {
        if truncated % 2.0 == 0.0 {
            truncated
        } else {
            truncated + x.signum()
        }
    } else {
        x.round()
    }
}

/// 数字输出：整数不带小数点，小数保留（与 Python f-string 表现一致）
pub fn fmt_num(value: f64) -> String {
    if value == 0.0 {
        return "0".to_string();
    }
    format!("{}", value)
}

/// 两位小数，顺手消掉 "-0.00"
pub fn fmt2(v: f64) -> String {
    let s = format!("{:.2}", v);
    if s == "-0.00" {
        "0.00".to_string()
    } else {
        s
    }
}

/// 去掉多余的尾零显示（用于球扁钢结果，如 18.30 → 18.30 保留两位更整齐）
pub fn fmt3(v: f64) -> String {
    let s = format!("{:.2}", v);
    if s == "-0.00" {
        "0.00".to_string()
    } else {
        s
    }
}

pub fn parse_f64(text: &str) -> Option<f64> {
    // 兼容中文输入法句号
    let cleaned = text.trim().replace('。', ".");
    if cleaned.is_empty() {
        return None;
    }
    cleaned.parse::<f64>().ok()
}

pub fn parse_int(text: &str) -> Option<i64> {
    text.trim().parse::<i64>().ok()
}

// ==================== 一、分力计算器 ====================

/// 合力按与水平线夹角分解：水平向右 Fx、垂直向上 Fy（角度逆时针为正）。
pub fn force_components(force: f64, angle_deg: f64) -> (f64, f64) {
    let rad = angle_deg.to_radians();
    (force * rad.cos(), force * rad.sin())
}

// ==================== 二、有限元锚泊计算板厚 ====================

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlateBranch {
    /// t ≤ 10 mm：固定 1.5 mm
    Fixed,
    /// t > 10 mm：0.1t + 0.5
    Linear,
    /// t > 10 mm 且计算值超过 3.2 mm：取上限
    Capped,
    /// 不做腐蚀扣除
    NoDeduction,
    /// 系泊：直接扣 2 mm
    Berthing,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlateResult {
    pub t: f64,
    pub tc: f64,
    pub tnet: f64,
    pub branch: PlateBranch,
}

/// 腐蚀余量与净板厚：t ≤ 10 → tc = 1.5；t > 10 → tc = 0.1t + 0.5（上限 3.2）。
pub fn plate_thickness(t: f64) -> Option<PlateResult> {
    if !(t > 0.0) {
        return None;
    }
    let (tc, branch) = if t <= 10.0 {
        (1.5, PlateBranch::Fixed)
    } else {
        let raw = 0.1 * t + 0.5;
        if raw > 3.2 {
            (3.2, PlateBranch::Capped)
        } else {
            (raw, PlateBranch::Linear)
        }
    };
    Some(PlateResult {
        t,
        tc,
        tnet: t - tc,
        branch,
    })
}

/// 腐蚀扣除方式（三选一）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CorrosionMode {
    /// 无腐蚀扣除
    None,
    /// 锚泊：与 plate_thickness 相同（t ≤ 10 → 1.5；t > 10 → 0.1t + 0.5，上限 3.2）
    Mooring,
    /// 系泊：直接扣 2 mm
    Berthing,
}

impl CorrosionMode {
    pub fn label(self) -> &'static str {
        match self {
            CorrosionMode::None => "无腐蚀扣除",
            CorrosionMode::Mooring => "锚泊腐蚀板厚扣除",
            CorrosionMode::Berthing => "系泊腐蚀板厚扣除",
        }
    }
}

/// 按所选方式扣除腐蚀增量，得到净板厚。
pub fn plate_net(t: f64, mode: CorrosionMode) -> Option<PlateResult> {
    if !(t > 0.0) {
        return None;
    }
    match mode {
        CorrosionMode::None => Some(PlateResult {
            t,
            tc: 0.0,
            tnet: t,
            branch: PlateBranch::NoDeduction,
        }),
        CorrosionMode::Mooring => plate_thickness(t),
        CorrosionMode::Berthing => {
            let tc = 2.0_f64.min(t);
            Some(PlateResult {
                t,
                tc,
                tnet: t - tc,
                branch: PlateBranch::Berthing,
            })
        }
    }
}

// ==================== 三、球扁钢等效角钢 ====================

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BulbResult {
    /// 球扁钢高度 h'w
    pub h_prime: f64,
    /// 球扁钢腹板厚度 t'w
    pub t_prime: f64,
    /// 等效角钢腹板高度 hw
    pub hw: f64,
    /// 等效角钢腹板厚度 tw
    pub tw: f64,
    /// 等效角钢翼板宽度 bf
    pub bf: f64,
    /// 等效角钢翼板厚度 tf
    pub tf: f64,
    /// 总高 H = hw + tf（应还原为 h'w）
    pub h: f64,
    /// 翼板宽度修正系数 α
    pub alpha: f64,
}

/// 球扁钢按 CSR / BV 规则等效为角钢：
/// hw = h'w − h'w/9.2 + 2；tf = h'w/9.2 − 2；tw = t'w；
/// bf = α (t'w + h'w/6.7 − 2)；α = 1.1 + ((120 − h'w)/3000)²（h'w ≤ 120），否则 1.0。
pub fn bulb_equivalent(h_prime: f64, t_prime: f64) -> Option<BulbResult> {
    if !(h_prime > 0.0) || !(t_prime > 0.0) {
        return None;
    }
    let tf = h_prime / 9.2 - 2.0;
    let hw = h_prime - h_prime / 9.2 + 2.0;
    let alpha = if h_prime <= 120.0 {
        let k = (120.0 - h_prime) / 3000.0;
        1.1 + k * k
    } else {
        1.0
    };
    let bf = alpha * (t_prime + h_prime / 6.7 - 2.0);
    Some(BulbResult {
        h_prime,
        t_prime,
        hw,
        tw: t_prime,
        bf,
        tf,
        h: hw + tf,
        alpha,
    })
}

// ==================== 四、线型坐标提取 ====================

#[derive(Debug, PartialEq)]
pub struct ParseError {
    pub line: usize,
    pub kind: ParseErrorKind,
}

#[derive(Debug, PartialEq)]
pub enum ParseErrorKind {
    /// 整段文本里没有任何同时含 X= 与 Y= 的行
    NoPoints,
}

#[derive(Debug, PartialEq)]
pub struct Parsed {
    pub points: Vec<(f64, f64)>,
    pub skipped: usize,
}

#[derive(Debug, PartialEq)]
pub struct Converted {
    pub lines: Vec<String>,
    pub skipped: usize,
}

/// 在行内查找 `X= 12.34` 这类数值：先剔除整行空白，再扫描 `X=` / `Y=`。
pub fn axis_value(line: &str, axis: char) -> Option<f64> {
    let chars: Vec<char> = line.chars().filter(|c| !c.is_whitespace()).collect();
    let mut i = 0usize;
    while i + 1 < chars.len() {
        if chars[i] == axis && chars[i + 1] == '=' {
            let mut j = i + 2;
            if j < chars.len() && (chars[j] == '+' || chars[j] == '-') {
                j += 1;
            }
            let digits_start = j;
            while j < chars.len() && chars[j].is_ascii_digit() {
                j += 1;
            }
            if j == digits_start {
                i += 2;
                continue;
            }
            if j < chars.len() && chars[j] == '.' {
                j += 1;
                while j < chars.len() && chars[j].is_ascii_digit() {
                    j += 1;
                }
            }
            let lit: String = chars[i + 2..j].iter().collect();
            if let Ok(v) = lit.parse::<f64>() {
                return Some(v);
            }
        }
        i += 1;
    }
    None
}

/// 逐行解析一对轴坐标：只保留同时含 `a=` 与 `b=` 的行，其他内容忽略并计数。
pub fn parse_axis_pair(raw: &str, a: char, b: char) -> Result<Parsed, ParseError> {
    let mut points = Vec::new();
    let mut skipped = 0usize;
    for line in raw.split('\n') {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        match (axis_value(line, a), axis_value(line, b)) {
            (Some(x), Some(y)) => points.push((x, y)),
            _ => skipped += 1,
        }
    }
    if points.is_empty() {
        return Err(ParseError {
            line: 0,
            kind: ParseErrorKind::NoPoints,
        });
    }
    Ok(Parsed { points, skipped })
}

/// 逐行解析端点坐标：只保留同时含 `X=` 与 `Y=` 的行，其他内容忽略并计数。
pub fn parse_points(raw: &str) -> Result<Parsed, ParseError> {
    parse_axis_pair(raw, 'X', 'Y')
}

pub fn convert_waterline(
    raw: &str,
    offset_x: f64,
    offset_y: f64,
    custom_z: &str,
) -> Result<Converted, ParseError> {
    let Parsed { points, skipped } = parse_points(raw)?;
    Ok(Converted {
        skipped,
        lines: points
            .into_iter()
            .map(|(x, y)| {
                let new_x = py_round(x + offset_x);
                let new_y = py_round(y + offset_y);
                format!("[{} {} {}]", fmt_num(new_x), fmt_num(new_y), custom_z)
            })
            .collect(),
    })
}

pub fn convert_cross(
    raw: &str,
    input_x: i64,
    offset_y: f64,
    offset_z: f64,
) -> Result<Converted, ParseError> {
    // 横剖面输入是 Y=（半宽）/ Z=（高度）成对出现
    let mut parsed = parse_axis_pair(raw, 'Y', 'Z')?;
    parsed.points.reverse();
    Ok(Converted {
        skipped: parsed.skipped,
        lines: parsed
            .points
            .into_iter()
            .map(|(y, z)| {
                // 横剖面固定输出半宽：Y 一律取绝对值（正向），便于先建左舷后镜像
                let new_y = py_round(y + offset_y).abs();
                let new_z = py_round(z + offset_z);
                format!("[{} {} {}]", input_x, fmt_num(new_y), fmt_num(new_z))
            })
            .collect(),
    })
}

pub fn convert_longitudinal(
    raw: &str,
    offset_x: f64,
    offset_z: f64,
    custom_y: &str,
) -> Result<Converted, ParseError> {
    // 纵剖面输入是 X= / Z= 成对出现
    let Parsed { points, skipped } = parse_axis_pair(raw, 'X', 'Z')?;
    Ok(Converted {
        skipped,
        lines: points
            .into_iter()
            .map(|(x, z)| {
                let new_x = py_round(x + offset_x);
                let new_z = py_round(z + offset_z);
                format!("[{} {} {}]", fmt_num(new_x), custom_y, fmt_num(new_z))
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn force_basic() {
        let (fx, fy) = force_components(100.0, 30.0);
        assert!((fx - 86.6025404).abs() < 1e-6);
        assert!((fy - 50.0).abs() < 1e-6);
        let (fx, fy) = force_components(50.0, 90.0);
        assert!(fx.abs() < 1e-9);
        assert!((fy - 50.0).abs() < 1e-9);
    }

    #[test]
    fn plate_branches() {
        let r = plate_thickness(8.0).unwrap();
        assert_eq!((r.tc, r.branch), (1.5, PlateBranch::Fixed));
        let r = plate_thickness(10.0).unwrap();
        assert_eq!((r.tc, r.branch), (1.5, PlateBranch::Fixed));
        let r = plate_thickness(14.0).unwrap();
        assert!((r.tc - 1.9).abs() < 1e-12);
        assert_eq!(r.branch, PlateBranch::Linear);
        assert!((r.tnet - 12.1).abs() < 1e-12);
        let r = plate_thickness(40.0).unwrap();
        assert_eq!(r.tc, 3.2);
        assert_eq!(r.branch, PlateBranch::Capped);
        assert!(plate_thickness(0.0).is_none());
        assert!(plate_thickness(-2.0).is_none());
    }

    #[test]
    fn bulb_matches_csr_formula() {
        // HP200×10：tf = 200/9.2-2 = 19.739，hw = 200-19.739 = 180.26，bf = 10+200/6.7-2 = 37.85
        let r = bulb_equivalent(200.0, 10.0).unwrap();
        assert!((r.tf - (200.0 / 9.2 - 2.0)).abs() < 1e-9);
        assert!((r.hw + r.tf - 200.0).abs() < 1e-9);
        assert!((r.h - 200.0).abs() < 1e-9);
        assert!((r.bf - (10.0 + 200.0 / 6.7 - 2.0)).abs() < 1e-9);
        assert_eq!(r.tw, 10.0);
        assert_eq!(r.alpha, 1.0);
    }

    #[test]
    fn bulb_alpha_below_120() {
        // h' = 100 ≤ 120：α = 1.1 + (20/3000)²
        let r = bulb_equivalent(100.0, 7.0).unwrap();
        let expected = 1.1 + (20.0f64 / 3000.0).powi(2);
        assert!((r.alpha - expected).abs() < 1e-12);
        assert!(r.alpha > 1.0999 && r.alpha < 1.1001);
    }

    #[test]
    fn waterline_matches_python() {
        let raw = "X= 1200.5 Y= -32.4\nX= 1240.0 Y= -30.1";
        let out = convert_waterline(raw, 0.0, 0.0, "1800").unwrap().lines;
        assert_eq!(out, vec!["[1200 -32 1800]", "[1240 -30 1800]"]);
    }

    #[test]
    fn cross_reverses_and_takes_abs() {
        let raw = "Y= 3400.0 Z= -18.2\nY= 3720.5 Z= -7.4";
        let out = convert_cross(raw, 5, 0.0, 0.0).unwrap().lines;
        assert_eq!(out, vec!["[5 3720 -7]", "[5 3400 -18]"]);
    }

    #[test]
    fn cross_half_breadth_all_positive() {
        // 右舷负半宽输入同样输出正向半宽，不需要保留原始符号
        let raw = "Y= -3400.0 Z= 5.0\nY= 3400.0 Z= -5.0";
        let out = convert_cross(raw, 5, 0.0, 0.0).unwrap().lines;
        assert_eq!(out, vec!["[5 3400 -5]", "[5 3400 5]"]);
    }

    #[test]
    fn longitudinal_keeps_custom_y() {
        let raw = "X= 3200.0 Z= -2.4\nX= 3460.0 Z= -1.9";
        let out = convert_longitudinal(raw, 0.0, 0.0, "3").unwrap().lines;
        assert_eq!(out, vec!["[3200 3 -2]", "[3460 3 -2]"]);
    }

    #[test]
    fn bank_rounding_matches_python() {
        assert_eq!(py_round(0.5), 0.0);
        assert_eq!(py_round(1.5), 2.0);
        assert_eq!(py_round(2.5), 2.0);
        assert_eq!(py_round(-0.5), 0.0);
        assert_eq!(py_round(-32.4), -32.0);
    }

    #[test]
    fn axis_value_ignores_all_whitespace() {
        assert_eq!(axis_value("X = 0000", 'X'), Some(0.0));
        assert_eq!(axis_value("X  =   1200.5", 'X'), Some(1200.5));
        assert_eq!(axis_value("X\t=\t-18", 'X'), Some(-18.0));
        assert_eq!(axis_value("X　=　88", 'X'), Some(88.0));
        assert_eq!(axis_value("Z = 5 Y = 6", 'X'), None);
        assert_eq!(axis_value("X=abc X= 9", 'X'), Some(9.0));
    }

    #[test]
    fn no_valid_lines_reports_error() {
        assert_eq!(
            parse_points("Node   X   Y\n------").unwrap_err().kind,
            ParseErrorKind::NoPoints
        );
    }

    #[test]
    fn corrosion_modes() {
        let n = plate_net(14.0, CorrosionMode::None).unwrap();
        assert_eq!((n.tc, n.tnet, n.branch), (0.0, 14.0, PlateBranch::NoDeduction));

        let m = plate_net(14.0, CorrosionMode::Mooring).unwrap();
        assert!((m.tc - 1.9).abs() < 1e-12);
        assert!((m.tnet - 12.1).abs() < 1e-12);
        assert_eq!(m.branch, PlateBranch::Linear);

        let b = plate_net(14.0, CorrosionMode::Berthing).unwrap();
        assert_eq!((b.tc, b.tnet, b.branch), (2.0, 12.0, PlateBranch::Berthing));

        let b2 = plate_net(1.5, CorrosionMode::Berthing).unwrap();
        assert_eq!((b2.tc, b2.tnet), (1.5, 0.0));

        assert!(plate_net(0.0, CorrosionMode::Berthing).is_none());
    }
}
