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

// ==================== 五、PATRAN 螺栓力转换 ====================

/// PATRAN 节点编号上限（超出会被导入拒绝）
pub const BOLT_NODE_MAX: i64 = 9_999_999;

/// Excel 复制出来的螺栓力表格里认得的列
#[derive(Clone, Copy, PartialEq, Debug)]
enum BoltCol {
    No,
    ForceX,
    ForceY,
    Radial,
}

/// 表头单元格 → 列语义。大小写、点号、空格、括号里的单位都不参与判断。
fn bolt_header_col(cell: &str) -> Option<BoltCol> {
    let lower = cell.trim().to_lowercase();
    if lower.is_empty() {
        return None;
    }
    let head: String = lower
        .chars()
        .take_while(|c| !matches!(c, '(' | '（'))
        .filter(|c| !matches!(c, ' ' | '.' | ':' | '：' | '_' | '\t' | '．'))
        .collect();
    if head.is_empty() {
        return None;
    }
    if head == "no" || head == "node" || head == "序号" || head == "编号" {
        return Some(BoltCol::No);
    }
    if head.starts_with("fx") {
        return Some(BoltCol::ForceX);
    }
    if head.starts_with("fy") {
        return Some(BoltCol::ForceY);
    }
    if head == "r" || head.starts_with("ri") || head.starts_with("rz") || head == "径向" || head == "径向力" {
        return Some(BoltCol::Radial);
    }
    None
}

/// 一行拆成单元格：Excel 粘贴是制表符分隔，手打或从网页复制则可能是多空格
fn bolt_cells(line: &str) -> Vec<String> {
    let raw: Vec<&str> = if line.contains('\t') {
        line.split('\t').collect()
    } else {
        line.split_whitespace().collect()
    };
    raw.into_iter().map(|c| c.trim().to_string()).collect()
}

/// 一行螺栓力：节点号由「起始节点 + 行序」算出，三个分量保留数字文本，便于在界面里手改
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BoltRow {
    pub node: String,
    pub fx: String,
    pub fy: String,
    pub rz: String,
}

/// 解析结果，顺带告诉界面认到了哪些列、跳过了几行
#[derive(Clone, Debug, Default)]
pub struct BoltParsed {
    pub rows: Vec<BoltRow>,
    pub has_no: bool,
    pub has_header: bool,
    /// 表头里没出现、按 0 补齐的分量名
    pub missing: Vec<&'static str>,
    /// 非数字、表头行以外的说明行被跳过多少条
    pub skipped: usize,
}

/// 把 Excel 表格转成螺栓力行。`start_node` 是第一行数据的节点号，之后逐行 +1。
pub fn parse_bolt_force(raw: &str, start_node: i64) -> Result<BoltParsed, String> {
    if !(1..=BOLT_NODE_MAX).contains(&start_node) {
        return Err(format!("起始节点编号需在 1–{BOLT_NODE_MAX} 之间"));
    }
    let lines: Vec<&str> = raw.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.is_empty() {
        return Err("还没有数据，请把 Excel 中的表格复制粘贴进来".to_string());
    }

    // 第一行：能认出表头关键字就当表头；认不出且全是数字，按位置推断列
    let first = bolt_cells(lines[0]);
    let mut cols: Vec<Option<BoltCol>> = first.iter().map(|c| bolt_header_col(c)).collect();
    let has_header = cols.iter().any(|c| c.is_some());
    let (order, data_start): (Vec<BoltCol>, usize) = if has_header {
        (
            cols.iter().flatten().copied().collect(),
            1,
        )
    } else {
        // 没有表头：4 列按 Excel 上的 No. / Ri / Fxi / Fyi 顺序，3 列按 Fxi / Fyi / Ri
        match first.len() {
            4 => (
                vec![
                    BoltCol::No,
                    BoltCol::Radial,
                    BoltCol::ForceX,
                    BoltCol::ForceY,
                ],
                0,
            ),
            3 => (
                vec![BoltCol::ForceX, BoltCol::ForceY, BoltCol::Radial],
                0,
            ),
            n => {
                return Err(format!(
                    "没认出表头（这行有 {n} 列）。请连同表头 No. / Ri(kN) / Fxi(kN) / Fyi(kN) 一起复制"
                ))
            }
        }
    };
    if !has_header {
        cols = order.iter().map(|c| Some(*c)).collect();
    }
    let has_no = order.contains(&BoltCol::No);

    let mut missing: Vec<&'static str> = Vec::new();
    if !order.contains(&BoltCol::ForceX) {
        missing.push("Fxi(kN)");
    }
    if !order.contains(&BoltCol::ForceY) {
        missing.push("Fyi(kN)");
    }
    if !order.contains(&BoltCol::Radial) {
        missing.push("Ri(kN)");
    }

    let num_at = |cells: &[String], col: BoltCol| -> String {
        cols.iter()
            .position(|c| *c == Some(col))
            .and_then(|p| cells.get(p))
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    };

    let mut skipped = 0usize;
    let mut body: Vec<(Option<f64>, String, String, String)> = Vec::new();
    for line in lines.iter().skip(data_start) {
        let cells = bolt_cells(line);
        let fx_raw = num_at(&cells, BoltCol::ForceX);
        let fy_raw = num_at(&cells, BoltCol::ForceY);
        let rz_raw = num_at(&cells, BoltCol::Radial);
        let no_raw = num_at(&cells, BoltCol::No);

        // 有 No. 列时编号必须是数字，否则多半是"合计/说明"行
        if has_no && parse_f64(&no_raw).is_none() {
            skipped += 1;
            continue;
        }
        // 三个分量至少有一个数字，且非空格都必须是合法数字
        let mut ok = true;
        let mut has_value = false;
        for v in [&fx_raw, &fy_raw, &rz_raw] {
            if v.is_empty() {
                continue;
            }
            if parse_f64(v).is_none() {
                ok = false;
                break;
            }
            has_value = true;
        }
        if !ok || !has_value {
            skipped += 1;
            continue;
        }
        body.push((parse_f64(&no_raw), fx_raw, fy_raw, rz_raw));
    }
    if body.is_empty() {
        return Err("没有解析到有效数据行，请检查是不是复制了表头却没复制数据".to_string());
    }

    // 带 No. 列时按 No. 升序排（Excel 里排乱了也能对回节点顺序）
    if has_no && body.iter().all(|r| r.0.is_some()) {
        body.sort_by(|a, b| {
            a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal)
        });
    }

    let count = body.len() as i64;
    let last_node = start_node + count - 1;
    if last_node > BOLT_NODE_MAX {
        return Err(format!(
            "节点编号会超出上限 {BOLT_NODE_MAX}（共 {count} 行），请把起始节点改小"
        ));
    }

    let rows = body
        .into_iter()
        .enumerate()
        .map(|(i, (_, fx, fy, rz))| BoltRow {
            node: (start_node + i as i64).to_string(),
            fx: bolt_num(&fx),
            fy: bolt_num(&fy),
            rz: bolt_num(&rz),
        })
        .collect();

    Ok(BoltParsed {
        rows,
        has_no,
        has_header,
        missing,
        skipped,
    })
}

/// 空单元格按 0 补，其余保留用户填写的数字文本（Excel 里的 -29.0 不会被改写成 -29）
fn bolt_num(cell: &str) -> String {
    let t = cell.trim();
    if t.is_empty() {
        "0".to_string()
    } else {
        t.to_string()
    }
}

/// 导出成 PARTRAN 能直接读的 csv：`Node 130001,<-25.9, 34.5, -42.400002>`，CRLF 换行、无表头
pub fn bolts_to_csv(rows: &[BoltRow]) -> String {
    let mut out = String::with_capacity(rows.len() * 40 + 8);
    for r in rows {
        out.push_str("Node ");
        out.push_str(r.node.trim());
        out.push_str(",<");
        for (i, v) in [r.fx.as_str(), r.fy.as_str(), r.rz.as_str()]
            .iter()
            .enumerate()
        {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(bolt_num(v).as_str());
        }
        out.push_str(">\r\n");
    }
    out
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

    #[test]
    fn bolt_parse_with_header() {
        // 用户 Excel 复制出来的原始形态：制表符分隔、数值后带空格
        let raw = "No.\tRi(kN)\tFxi(kN)\tFyi(kN)\n\
                   1\t18.2 \t-29.0 \t-38.5 \n\
                   2\t22.5 \t-29.0 \t-38.5 \n";
        let p = parse_bolt_force(raw, 130001).unwrap();
        assert_eq!(p.rows.len(), 2);
        assert!(p.has_header && p.has_no);
        assert!(p.missing.is_empty());
        assert_eq!(p.rows[0].node, "130001");
        assert_eq!(
            (
                p.rows[0].fx.as_str(),
                p.rows[0].fy.as_str(),
                p.rows[0].rz.as_str()
            ),
            ("-29.0", "-38.5", "18.2")
        );
        assert_eq!(p.rows[1].node, "130002");
        let csv = bolts_to_csv(&p.rows);
        assert_eq!(
            csv.lines().next().unwrap(),
            "Node 130001,<-29.0, -38.5, 18.2>"
        );
        assert!(csv.ends_with("\r\n"));
    }

    #[test]
    fn bolt_missing_columns_default_zero() {
        let raw = "No.\tFxi(kN)\n1\t-29.0\n2\t-30.5\n";
        let p = parse_bolt_force(raw, 1).unwrap();
        assert_eq!(p.missing, vec!["Fyi(kN)", "Ri(kN)"]);
        assert_eq!(p.rows[0].fy, "0");
        assert_eq!(p.rows[0].rz, "0");
        assert_eq!(
            bolts_to_csv(&p.rows[0..1]).trim_end(),
            "Node 1,<-29.0, 0, 0>"
        );
    }

    #[test]
    fn bolt_sorts_by_no() {
        let raw = "No.\tRi(kN)\tFxi(kN)\tFyi(kN)\n\
                   3\t30\t-1\t-2\n\
                   1\t10\t-1\t-2\n\
                   2\t20\t-1\t-2\n";
        let p = parse_bolt_force(raw, 900).unwrap();
        assert_eq!(p.rows.len(), 3);
        assert_eq!(p.rows[0].node, "900");
        assert_eq!(p.rows[0].rz, "10");
        assert_eq!(p.rows[2].node, "902");
        assert_eq!(p.rows[2].rz, "30");
    }

    #[test]
    fn bolt_without_header_uses_column_order() {
        // 4 列无表头：No. / Ri / Fxi / Fyi
        let raw = "1\t18.2\t-29.0\t-38.5\n2\t22.5\t-29.0\t-38.5\n";
        let p = parse_bolt_force(raw, 1).unwrap();
        assert_eq!(p.rows.len(), 2);
        assert!(!p.has_header);
        assert_eq!(p.rows[1].node, "2");
        assert_eq!(p.rows[1].rz, "22.5");
        assert_eq!(p.rows[1].fx, "-29.0");
    }

    #[test]
    fn bolt_skips_total_rows() {
        let raw = "No.\tRi(kN)\tFxi(kN)\tFyi(kN)\n\
                   1\t18.2\t-29\t-38.5\n\
                   合计\t18.2\t-29\t-38.5\n\
                   2\t22.5\t-29\t-38.5\n";
        let p = parse_bolt_force(raw, 1).unwrap();
        assert_eq!(p.rows.len(), 2);
        assert_eq!(p.skipped, 1);
        assert_eq!(p.rows[1].node, "2");
    }

    #[test]
    fn bolt_rejects_bad_input() {
        assert!(parse_bolt_force("", 1).is_err());
        assert!(parse_bolt_force("No.\tRi(kN)\n1\t2\n", 0).is_err());
        assert!(parse_bolt_force("说明文字\n1 2 3 4 5\n", 1).is_err());
        // 起始节点太靠后，最后一行会越界
        let raw = "No.\tRi(kN)\tFxi(kN)\tFyi(kN)\n1\t1\t1\t1\n2\t2\t2\t2\n";
        assert!(parse_bolt_force(raw, BOLT_NODE_MAX).is_err());
    }
}
