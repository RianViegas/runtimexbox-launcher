//! Cenario de fundo do Painel antigo, refeito sem imagens: por do sol neon com sol listrado, cidade,
//! mar com reflexo, coqueiros e estrelas piscando. As partes fixas sao rasterizadas uma vez (2x) em
//! duas texturas (fundo e coqueiros); estrelas, janelas e reflexo sao animados entre as duas.
use eframe::egui::{self, Color32, ColorImage, Mesh, Pos2, Rect, TextureHandle, TextureOptions, Vec2, pos2, vec2};

const W: f32 = 1280.0;
const H: f32 = 820.0;
const ESC: f32 = 2.0; // resolucao das texturas
const HORIZ: f32 = 540.0;
const COQUEIRO: &str = "M96,400 C100,300 92,200 104,110 L112,110 C102,200 110,300 110,400 Z M108,106 C80,70 40,72 0,120 C40,96 76,94 108,112 Z M108,106 C136,70 176,72 200,122 C170,96 138,94 108,112 Z M108,104 C90,60 60,36 22,40 C60,50 86,72 106,108 Z M108,104 C128,58 158,36 192,44 C156,52 130,74 110,108 Z M108,102 C106,60 116,24 140,0 C124,30 116,64 112,104 Z M108,108 C80,110 50,140 36,190 C60,150 86,126 108,116 Z M108,108 C140,112 168,142 178,192 C156,152 132,128 108,116 Z";
// Area dos coqueiros na cena (recortada em 1280x820)
const COQ_X0: f32 = 690.0;
const COQ_Y0: f32 = 80.0;

#[derive(Clone, Copy)]
struct Pisca {
    de: f32,
    ate: f32,
    periodo: f32,
    atraso: f32,
}

impl Pisca {
    /// Vai e volta (AutoReverse) entre de e ate.
    fn valor(&self, t: f32) -> f32 {
        let t = (t - self.atraso).max(0.0) / self.periodo;
        let f = t % 2.0;
        let k = if f < 1.0 { f } else { 2.0 - f };
        let k = k * k * (3.0 - 2.0 * k);
        self.de + (self.ate - self.de) * k
    }
}

struct Estrela {
    p: Pos2,
    r: f32,
    opac: f32,
    pisca: Option<Pisca>,
}

struct Janela {
    p: Pos2,
    cor: Color32,
    pisca: Pisca,
}

struct Reflexo {
    r: Rect,
    cor: Color32,
    pisca: Pisca,
}

pub struct Cena {
    fundo: TextureHandle,
    coqueiros: TextureHandle,
    coq_rect: Rect,
    estrelas: Vec<Estrela>,
    janelas: Vec<Janela>,
    reflexos: Vec<Reflexo>,
}

/// Gerador simples e deterministico (a cena sai sempre igual).
struct Rng(u64);
impl Rng {
    fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    fn n(&mut self, max: i32) -> i32 {
        ((self.f() * max as f32) as i32).min(max - 1)
    }
}

fn hex(s: &str) -> [f32; 4] {
    let v = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0);
    let (a, rgb) = if s.len() > 7 { ((v >> 24) as f32 / 255.0, v & 0xFFFFFF) } else { (1.0, v) };
    [((rgb >> 16) & 255) as f32 / 255.0, ((rgb >> 8) & 255) as f32 / 255.0, (rgb & 255) as f32 / 255.0, a]
}

fn c32(c: [f32; 4], opac: f32) -> Color32 {
    Color32::from_rgba_unmultiplied((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, (c[3] * opac * 255.0) as u8)
}

fn grad(stops: &[(f32, [f32; 4])], t: f32) -> [f32; 4] {
    let t = t.clamp(0.0, 1.0);
    for w in stops.windows(2) {
        let ((a, ca), (b, cb)) = (w[0], w[1]);
        if t <= b {
            let k = if b > a { (t - a) / (b - a) } else { 0.0 };
            return std::array::from_fn(|i| ca[i] + (cb[i] - ca[i]) * k);
        }
    }
    stops.last().unwrap().1
}

/// Imagem RGBA em f32 (alfa nao pre-multiplicado), coordenadas da cena * ESC, com origem deslocada.
struct Img {
    w: usize,
    h: usize,
    x0: f32,
    y0: f32,
    px: Vec<[f32; 4]>,
}

impl Img {
    fn nova(x0: f32, y0: f32, w: f32, h: f32) -> Img {
        let (w, h) = ((w * ESC) as usize, (h * ESC) as usize);
        Img { w, h, x0, y0, px: vec![[0.0; 4]; w * h] }
    }

    fn por(&mut self, i: usize, c: [f32; 4], a: f32) {
        let a = (c[3] * a).clamp(0.0, 1.0);
        if a <= 0.0 {
            return;
        }
        let d = &mut self.px[i];
        let oa = a + d[3] * (1.0 - a);
        for k in 0..3 {
            d[k] = (c[k] * a + d[k] * d[3] * (1.0 - a)) / oa.max(1e-6);
        }
        d[3] = oa;
    }

    /// Preenche por pixel numa caixa (coords da cena), com cor e cobertura vindas de `f(x, y)`.
    fn campo(&mut self, r: Rect, f: impl Fn(f32, f32) -> Option<[f32; 4]>) {
        let x0 = (((r.min.x - self.x0) * ESC).floor().max(0.0)) as usize;
        let x1 = (((r.max.x - self.x0) * ESC).ceil().max(0.0) as usize).min(self.w);
        let y0 = (((r.min.y - self.y0) * ESC).floor().max(0.0)) as usize;
        let y1 = (((r.max.y - self.y0) * ESC).ceil().max(0.0) as usize).min(self.h);
        for y in y0..y1 {
            for x in x0..x1 {
                let (cx, cy) = (self.x0 + (x as f32 + 0.5) / ESC, self.y0 + (y as f32 + 0.5) / ESC);
                if let Some(c) = f(cx, cy) {
                    self.por(y * self.w + x, c, 1.0);
                }
            }
        }
    }

    /// Poligono(s) com regra nonzero e anti-aliasing (4 sub-linhas, cobertura horizontal exata).
    fn poligono(&mut self, contornos: &[Vec<Pos2>], cor: impl Fn(f32, f32) -> [f32; 4]) {
        let pts: Vec<Pos2> = contornos
            .iter()
            .flatten()
            .map(|p| pos2((p.x - self.x0) * ESC, (p.y - self.y0) * ESC))
            .collect();
        if pts.is_empty() {
            return;
        }
        let (mut ymin, mut ymax) = (f32::MAX, f32::MIN);
        for p in &pts {
            ymin = ymin.min(p.y);
            ymax = ymax.max(p.y);
        }
        let mut arestas = Vec::new();
        for c in contornos {
            let n = c.len();
            for i in 0..n {
                let a = c[i];
                let b = c[(i + 1) % n];
                let a = pos2((a.x - self.x0) * ESC, (a.y - self.y0) * ESC);
                let b = pos2((b.x - self.x0) * ESC, (b.y - self.y0) * ESC);
                if a.y != b.y {
                    arestas.push((a, b));
                }
            }
        }
        let y0 = (ymin.floor().max(0.0)) as usize;
        let y1 = (ymax.ceil().max(0.0) as usize).min(self.h);
        let mut cob = vec![0f32; self.w];
        const SUB: usize = 4;
        for y in y0..y1 {
            cob.iter_mut().for_each(|c| *c = 0.0);
            let (mut usado0, mut usado1) = (self.w, 0);
            for s in 0..SUB {
                let sy = y as f32 + (s as f32 + 0.5) / SUB as f32;
                let mut xs: Vec<(f32, i32)> = arestas
                    .iter()
                    .filter_map(|(a, b)| {
                        let (lo, hi, dir) = if a.y < b.y { (a, b, 1) } else { (b, a, -1) };
                        (sy >= lo.y && sy < hi.y).then(|| (lo.x + (sy - lo.y) / (hi.y - lo.y) * (hi.x - lo.x), dir))
                    })
                    .collect();
                xs.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut wind = 0;
                for i in 0..xs.len() {
                    let antes = wind;
                    wind += xs[i].1;
                    if antes == 0 && wind != 0 {
                        // inicio de vao; acha o fim
                        let ini = xs[i].0;
                        let mut w2 = wind;
                        let mut fim = ini;
                        for x in xs.iter().skip(i + 1) {
                            w2 += x.1;
                            if w2 == 0 {
                                fim = x.0;
                                break;
                            }
                        }
                        let (a, b) = (ini.max(0.0), fim.min(self.w as f32));
                        if b <= a {
                            continue;
                        }
                        let (ia, ib) = (a.floor() as usize, (b.ceil() as usize).min(self.w));
                        usado0 = usado0.min(ia);
                        usado1 = usado1.max(ib);
                        for px in ia..ib {
                            let l = (px as f32).max(a);
                            let r = ((px + 1) as f32).min(b);
                            cob[px] += (r - l).max(0.0) / SUB as f32;
                        }
                    }
                }
            }
            for x in usado0..usado1 {
                if cob[x] > 0.0 {
                    let c = cor(self.x0 + (x as f32 + 0.5) / ESC, self.y0 + (y as f32 + 0.5) / ESC);
                    self.por(y * self.w + x, c, cob[x].min(1.0));
                }
            }
        }
    }

    fn textura(&self, ctx: &egui::Context, nome: &str) -> TextureHandle {
        let mut rgba = Vec::with_capacity(self.w * self.h * 4);
        for p in &self.px {
            rgba.extend([(p[0] * 255.0) as u8, (p[1] * 255.0) as u8, (p[2] * 255.0) as u8, (p[3] * 255.0) as u8]);
        }
        let img = ColorImage::from_rgba_unmultiplied([self.w, self.h], &rgba);
        ctx.load_texture(nome, img, TextureOptions::LINEAR)
    }
}

fn retangulo(r: Rect) -> Vec<Vec<Pos2>> {
    vec![vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()]]
}

fn circulo(c: Pos2, raio: f32) -> Vec<Vec<Pos2>> {
    vec![(0..160).map(|i| c + Vec2::angled(i as f32 / 160.0 * std::f32::consts::TAU) * raio).collect()]
}

/// Le o caminho SVG/XAML (M, L, C, Z absolutos) e achata as curvas.
fn caminho(d: &str) -> Vec<Vec<Pos2>> {
    let mut toks = Vec::new();
    let mut num = String::new();
    for ch in d.chars() {
        if ch.is_ascii_alphabetic() {
            if !num.is_empty() {
                toks.push(num.clone());
                num.clear();
            }
            toks.push(ch.to_string());
        } else if ch == ',' || ch.is_whitespace() {
            if !num.is_empty() {
                toks.push(num.clone());
                num.clear();
            }
        } else {
            num.push(ch);
        }
    }
    if !num.is_empty() {
        toks.push(num);
    }
    let mut it = toks.into_iter().peekable();
    let mut cont: Vec<Vec<Pos2>> = Vec::new();
    let mut atual: Vec<Pos2> = Vec::new();
    let mut cmd = 'M';
    let ponto = |it: &mut std::iter::Peekable<std::vec::IntoIter<String>>| -> Option<Pos2> {
        let x: f32 = it.next()?.parse().ok()?;
        let y: f32 = it.next()?.parse().ok()?;
        Some(pos2(x, y))
    };
    while let Some(t) = it.peek().cloned() {
        if t.chars().all(|c| c.is_ascii_alphabetic()) {
            it.next();
            cmd = t.chars().next().unwrap();
            if cmd == 'Z' {
                if !atual.is_empty() {
                    cont.push(std::mem::take(&mut atual));
                }
                continue;
            }
        }
        match cmd {
            'M' => {
                if !atual.is_empty() {
                    cont.push(std::mem::take(&mut atual));
                }
                let Some(p) = ponto(&mut it) else { break };
                atual.push(p);
                cmd = 'L';
            }
            'L' => {
                let Some(p) = ponto(&mut it) else { break };
                atual.push(p);
            }
            'C' => {
                let (Some(a), Some(b), Some(c)) = (ponto(&mut it), ponto(&mut it), ponto(&mut it)) else { break };
                let p0 = *atual.last().unwrap_or(&a);
                for i in 1..=20 {
                    let t = i as f32 / 20.0;
                    let u = 1.0 - t;
                    let p = p0.to_vec2() * (u * u * u) + a.to_vec2() * (3.0 * u * u * t) + b.to_vec2() * (3.0 * u * t * t) + c.to_vec2() * (t * t * t);
                    atual.push(p.to_pos2());
                }
            }
            _ => {
                it.next();
            }
        }
    }
    if !atual.is_empty() {
        cont.push(atual);
    }
    cont
}

/// Path com Stretch=Fill: encaixa os limites da geometria no retangulo (espelhado se pedido).
fn encaixar(g: &[Vec<Pos2>], r: Rect, espelho: bool) -> Vec<Vec<Pos2>> {
    let mut b = Rect::NOTHING;
    for p in g.iter().flatten() {
        b.extend_with(*p);
    }
    g.iter()
        .map(|c| {
            c.iter()
                .map(|p| {
                    let mut u = (p.x - b.min.x) / b.width();
                    if espelho {
                        u = 1.0 - u;
                    }
                    pos2(r.min.x + u * r.width(), r.min.y + (p.y - b.min.y) / b.height() * r.height())
                })
                .collect()
        })
        .collect()
}

fn dentro(p: Pos2, contornos: &[Vec<Pos2>]) -> bool {
    let mut w = 0;
    for c in contornos {
        for i in 0..c.len() {
            let (a, b) = (c[i], c[(i + 1) % c.len()]);
            if (a.y <= p.y) != (b.y <= p.y) {
                let x = a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
                if x > p.x {
                    w += if b.y > a.y { 1 } else { -1 };
                }
            }
        }
    }
    w != 0
}

impl Cena {
    pub fn nova(ctx: &egui::Context) -> Cena {
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        let mut f = Img::nova(0.0, 0.0, W, H);

        // ceu
        let ceu = [(0.0, hex("#0B0220")), (0.35, hex("#2B0B4F")), (0.62, hex("#8A1F7E")), (0.85, hex("#FF3D6E")), (1.0, hex("#FF9A4A"))];
        f.campo(Rect::from_min_max(pos2(0.0, 0.0), pos2(W, HORIZ)), |_, y| Some(grad(&ceu, y / HORIZ)));

        // estrelas (animadas, desenhadas por cima do fundo; as que ficariam atras do sol saem)
        let sol_c = pos2(1000.0, 420.0);
        let mut estrelas = Vec::new();
        for _ in 0..150 {
            let r = (0.8 + rng.f() * 2.0) / 2.0;
            let opac = 0.2 + rng.f() * 0.7;
            let p = pos2(rng.f() * W, rng.f() * 330.0);
            let pisca = (rng.f() < 0.45).then(|| Pisca { de: 0.1 + rng.f() * 0.2, ate: 0.6 + rng.f() * 0.4, periodo: 1.2 + rng.f() * 2.5, atraso: rng.f() * 3.0 });
            if p.distance(sol_c) > 202.0 {
                estrelas.push(Estrela { p, r, opac, pisca });
            }
        }

        // brilho atras do sol
        let brilho = [(0.0, hex("#88FF6B9D")), (0.45, hex("#33FF3D6E")), (1.0, hex("#00FF3D6E"))];
        f.campo(Rect::from_center_size(sol_c, Vec2::splat(800.0)), |x, y| {
            let d = pos2(x, y).distance(sol_c) / 400.0;
            (d <= 1.0).then(|| grad(&brilho, d))
        });

        // sol listrado
        let sol = [(0.0, hex("#FFF27A")), (0.45, hex("#FFA24D")), (1.0, hex("#FF2A6D"))];
        let faixas = [(0.0, 0.5), (0.53, 0.6), (0.645, 0.7), (0.76, 0.8)];
        f.poligono(&circulo(sol_c, 200.0), |_, y| {
            let t = (y - 220.0) / 400.0;
            let mut c = grad(&sol, t);
            if !faixas.iter().any(|(a, b)| t >= *a && t < *b) {
                c[3] = 0.0;
            }
            c
        });

        // cidade
        let predio = hex("#260A40");
        let cores = [hex("#FFD166"), hex("#FF7AA2"), hex("#7AE2FF")];
        let mut janelas = Vec::new();
        let mut x = 560.0;
        while x < W {
            let w = 14.0 + rng.n(22) as f32;
            let mut h = 14.0 + rng.n(56) as f32;
            if rng.f() < 0.18 {
                h += 40.0 + rng.n(50) as f32;
            }
            f.poligono(&retangulo(Rect::from_min_size(pos2(x, HORIZ - h), vec2(w, h))), |_, _| predio);
            for _ in 0..(h / 7.0) as i32 {
                if rng.f() > 0.4 {
                    continue;
                }
                let cor = cores[rng.n(3) as usize];
                let op = 0.35 + rng.f() * 0.5;
                let p = pos2(x + 3.0 + rng.n(((w - 6.0) as i32).max(1)) as f32, HORIZ - h + 5.0 + rng.n(((h - 8.0) as i32).max(1)) as f32);
                if rng.f() < 0.15 {
                    janelas.push(Janela { p, cor: c32(cor, 1.0), pisca: Pisca { de: 0.15, ate: 0.9, periodo: 0.8 + rng.f() * 3.0, atraso: rng.f() * 4.0 } });
                } else {
                    let mut c = cor;
                    c[3] = op;
                    f.poligono(&retangulo(Rect::from_min_size(p, vec2(2.0, 2.0))), move |_, _| c);
                }
            }
            x += w + rng.n(3) as f32;
        }

        // mar e horizonte
        let mar = [(0.0, hex("#46104F")), (0.4, hex("#1C0733")), (1.0, hex("#07020F"))];
        f.campo(Rect::from_min_max(pos2(0.0, HORIZ), pos2(W, H)), |_, y| Some(grad(&mar, (y - HORIZ) / (H - HORIZ))));
        let mut linha = hex("#FFB36B");
        linha[3] = 0.55;
        f.campo(Rect::from_min_max(pos2(0.0, HORIZ - 1.0), pos2(W, HORIZ + 1.0)), |_, _| Some(linha));

        // reflexo do sol (animado)
        let mut reflexos = Vec::new();
        for i in 0..16 {
            let fi = i as f32;
            let larg = 330.0 - fi * 18.0 + rng.n(24) as f32;
            let op = 0.6 - fi * 0.035;
            let cor = if i < 6 { hex("#FFB36B") } else { hex("#FF6B9D") };
            let xx = 1000.0 - larg / 2.0 + (rng.n(20) - 10) as f32;
            let yy = HORIZ + 8.0 + fi * 5.0 + fi * fi * 0.9;
            reflexos.push(Reflexo {
                r: Rect::from_min_size(pos2(xx, yy), vec2(larg, 2.0 + fi * 0.35)),
                cor: c32(cor, 1.0),
                pisca: Pisca { de: op * 0.45, ate: op, periodo: 1.5 + rng.f() * 1.5, atraso: rng.f() * 2.0 },
            });
        }

        // coqueiros (camada da frente)
        let mut c = Img::nova(COQ_X0, COQ_Y0, W - COQ_X0, H - COQ_Y0);
        let g = caminho(COQUEIRO);
        let p1 = encaixar(&g, Rect::from_min_size(pos2(700.0, 250.0), vec2(190.0, 330.0)), true);
        let p2 = encaixar(&g, Rect::from_min_size(pos2(1060.0, 90.0), vec2(280.0, 740.0)), false);
        let p3 = encaixar(&g, Rect::from_min_size(pos2(950.0, 380.0), vec2(120.0, 210.0)), false);
        c.poligono(&p1, |_, _| hex("#0C0316"));
        c.poligono(&p2, |_, _| hex("#07010E"));
        c.poligono(&p3, |_, _| hex("#120522"));
        let todos: Vec<Vec<Pos2>> = p1.iter().chain(&p2).chain(&p3).cloned().collect();
        estrelas.retain(|e| !dentro(e.p, &todos));

        Cena {
            fundo: f.textura(ctx, "cena-fundo"),
            coqueiros: c.textura(ctx, "cena-coqueiros"),
            coq_rect: Rect::from_min_max(pos2(COQ_X0, COQ_Y0), pos2(W, H)),
            estrelas,
            janelas,
            reflexos,
        }
    }

    /// Desenha a cena cobrindo `tela` (UniformToFill, centralizada) e os veus escuros por cima.
    pub fn desenhar(&self, p: &egui::Painter, tela: Rect, t: f32) {
        let s = (tela.width() / W).max(tela.height() / H);
        let o = tela.center() - vec2(W, H) * s / 2.0;
        let m = |q: Pos2| pos2(o.x + q.x * s, o.y + q.y * s);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        p.image(self.fundo.id(), Rect::from_min_max(m(pos2(0.0, 0.0)), m(pos2(W, H))), uv, Color32::WHITE);
        for e in &self.estrelas {
            let a = e.pisca.map(|k| k.valor(t)).unwrap_or(e.opac);
            p.circle_filled(m(e.p), (e.r * s).max(0.6), Color32::from_white_alpha((a * 255.0) as u8));
        }
        for j in &self.janelas {
            let r = Rect::from_min_max(m(j.p), m(j.p + vec2(2.0, 2.0)));
            p.rect_filled(r, 0.0, j.cor.gamma_multiply(j.pisca.valor(t)));
        }
        for r in &self.reflexos {
            let q = Rect::from_min_max(m(r.r.min), m(r.r.max));
            p.rect_filled(q, 2.0 * s, r.cor.gamma_multiply(r.pisca.valor(t)));
        }
        p.image(self.coqueiros.id(), Rect::from_min_max(m(self.coq_rect.min), m(self.coq_rect.max)), uv, Color32::WHITE);

        // veus: escurece a esquerda (onde ficam os cartoes) e as bordas de cima e de baixo
        let v = |a: u8| Color32::from_rgba_unmultiplied(8, 3, 18, a);
        gradiente(p, tela, true, &[(0.0, v(0xD9)), (0.45, v(0x8C)), (1.0, v(0x33))]);
        gradiente(p, tela, false, &[(0.0, v(0x66)), (0.15, v(0)), (0.8, v(0)), (1.0, v(0xAA))]);
    }
}

/// Faixas de gradiente linear (horizontal ou vertical) com malha de cores.
pub fn gradiente(p: &egui::Painter, r: Rect, horizontal: bool, stops: &[(f32, Color32)]) {
    let mut m = Mesh::default();
    for w in stops.windows(2) {
        let ((a, ca), (b, cb)) = (w[0], w[1]);
        let q = if horizontal {
            Rect::from_min_max(pos2(r.min.x + a * r.width(), r.min.y), pos2(r.min.x + b * r.width(), r.max.y))
        } else {
            Rect::from_min_max(pos2(r.min.x, r.min.y + a * r.height()), pos2(r.max.x, r.min.y + b * r.height()))
        };
        let i = m.vertices.len() as u32;
        let (c0, c1, c2, c3) = if horizontal { (ca, cb, cb, ca) } else { (ca, ca, cb, cb) };
        m.colored_vertex(q.left_top(), c0);
        m.colored_vertex(q.right_top(), c1);
        m.colored_vertex(q.right_bottom(), c2);
        m.colored_vertex(q.left_bottom(), c3);
        m.add_triangle(i, i + 1, i + 2);
        m.add_triangle(i, i + 2, i + 3);
    }
    p.add(m);
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn coqueiro_tem_8_partes() {
        let g = caminho(COQUEIRO);
        assert_eq!(g.len(), 8);
        assert!(g.iter().all(|c| c.len() > 10));
    }
}
