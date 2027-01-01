// Wartości w różnych miejscach html"...": błędne i dobre.
// Korzystają z nich html_miejsca.rs i kompilator_w_sowie.rs.
#![allow(dead_code)]

// Literał w kilku liniach, więc cudzysłów nie wymaga niczego szczególnego. x i y to String, h to Html.
fn literal(html: &str) -> String {
    format!("  return html\"\n    {html}\n    \"\n")
}

pub const WRONG: &[(&str, &str)] = &[
    ("<h1 title={x}>", "wartość atrybutu title bez cudzysłowu; napisz title='{...}'"),
    ("<td width = 1{x}>", "wartość atrybutu width bez cudzysłowu"),
    ("<a onclick=\"f('{x}')\">", "wartość w onclick, czyli w kodzie"),
    ("<a OnClick='{x}'>", "wartość w onclick, czyli w kodzie"),
    ("<a hx-on:click=\"{x}\">", "wartość w hx-on:click, czyli w kodzie"),
    ("<a href=\"javascript:f('{x}')\">", "wartość w href z javascript:, czyli w kodzie"),
    ("<a href=\" java script:/{x}\">", "wartość w href z javascript:, czyli w kodzie"),
    ("<a href=\"{x}:{y}\">", "adres w href zaczyna się od wartości, a za nią stoi `:`"),
    ("<iframe srcdoc=\"{x}\"></iframe>", "wartość w srcdoc"),
    ("<script>var a = \"{x}\"</script>", "wartość w <script>, czyli w kodzie"),
    ("<SCRIPT src='/a.js'>{x}</SCRIPT>", "wartość w <script>, czyli w kodzie"),
    ("<script>if (1 </script{x}>", "wartość w <script>, czyli w kodzie"),
    ("<style>a {x}</style>", "wartość w <style>"),
    ("<{x}>", "wartość w nazwie tagu"),
    ("</{x}>", "wartość w nazwie tagu"),
    ("<!{x}>", "wartość w nazwie tagu"),
    ("<a data-{h}=\"1\">", "wartość w nazwie atrybutu"),
    ("<a {h}=\"1\">", "wartość w nazwie atrybutu"),
    ("<a {x}>", "w tagu można wstawić tylko Html z atrybutami, np. html\" checked\", a jest String"),
    ("<a{h} {x}>", "a jest String"),
    ("<h{len(x)}>", "a jest Int"),
    ("<script {h}>{x}</script>", "wartość w <script>, czyli w kodzie"),
    ("<script{h}>{x}</script>", "wartość w <script>, czyli w kodzie"),
    ("<a href='{x}", "tag <a nie kończy się w tym samym literale html\""),
    ("<a class=\"b\"", "tag <a nie kończy się"),
    ("<script>", "<script> nie kończy się"),
    ("<!-- a --", "komentarz <!-- nie kończy się"),
    ("<!-- {x} -->", "wartość w komentarzu <!--"),
    ("<!--!>{x}-->", "wartość w komentarzu <!--"),
    ("<!---!>{x}-->", "wartość w komentarzu <!--"),
    ("<!doctype {x}>", "wartość w znaczniku <!"),
];

// Literał, wartość x i strona, która ma wyjść. h to html"<b title='1'>&amp;</b>", a c to html" checked".
pub const RIGHT: &[(&str, &str, &str)] = &[
    ("<p>{x}</p>{h}", "<i>", "<p>&lt;i&gt;</p><b title='1'>&amp;</b>"),
    ("a < b {x} <3 </ <!doctype html><!-- <a>-> --><i>{x}</i>", "'", "a < b &#39; <3 </ <!doctype html><!-- <a>-> --><i>&#39;</i>"),
    ("<!-->{x}<!--->{x}<!---->{x}<!-- --!>{x}", "<", "<!-->&lt;<!--->&lt;<!---->&lt;<!-- --!>&lt;"),
    ("<a title=\"{x}\" class='{x}'>", "\" onclick='f()", "<a title=\"&quot; onclick=&#39;f()\" class='&quot; onclick=&#39;f()'>"),
    ("<a title='{h}'>", "", "<a title='&lt;b title=&#39;1&#39;&gt;&amp;&lt;/b&gt;'>"),
    ("<a href=\"{x}\">", "/faktury/1?a=b&c", "<a href=\"/faktury/1?a=b&amp;c\">"),
    ("<a href=\"{x}\">", "https://example.com/a:b", "<a href=\"https://example.com/a:b\">"),
    ("<a href=\"{x}\">", "HTTP://example.com", "<a href=\"HTTP://example.com\">"),
    ("<a href=\"{x}\">", "mailto:a@example.com", "<a href=\"mailto:a@example.com\">"),
    ("<a href=\"{x}\">", "tel:+48123", "<a href=\"tel:+48123\">"),
    ("<a href=\"{x}\">", "strona?a=javascript:1", "<a href=\"strona?a=javascript:1\">"),
    ("<a href=\"{x}\">", "#a:b", "<a href=\"#a:b\">"),
    ("<a href=\"{x}\">", "", "<a href=\"\">"),
    ("<a href=\"{x}\">", "javascript:alert(1)", "<a href=\"about:invalid\">"),
    ("<a HREF='{x}'>", " Java\\tScript\\n:alert(1)", "<a HREF='about:invalid'>"),
    ("<a href = \" {x}\">", "vbscript:a", "<a href = \" about:invalid\">"),
    ("<iframe src=\"{x}\"></iframe>", "data:text/html,<script>", "<iframe src=\"about:invalid\"></iframe>"),
    ("<form action=\"{x}/a\"><button formaction=\"{x}\">", "javascript:1//", "<form action=\"about:invalid/a\"><button formaction=\"about:invalid\">"),
    ("<a href=\"java{x}\">", "script:alert(1)", "<a href=\"javaabout:invalid\">"),
    ("<a href=\"{x}{x}\">", "a/", "<a href=\"a/a/\">"),
    ("<a href=\"/a/{x}\">", "javascript:1", "<a href=\"/a/javascript:1\">"),
    ("<a href=\"https:{x}\">", "javascript:1", "<a href=\"https:javascript:1\">"),
    ("<img src=\"data:image/png;base64,{x}\">", "AA:B", "<img src=\"data:image/png;base64,AA:B\">"),
    ("<a href=\"{[x, x]}\">", "javascript:1", "<a href=\"about:invalidabout:invalid\">"),
    ("<a data-href=\"{x}\" hx-get='{x}'>", "javascript:1", "<a data-href=\"javascript:1\" hx-get='javascript:1'>"),
    ("<input type=\"checkbox\"{c} name=\"{x}\">", "a", "<input type=\"checkbox\" checked name=\"a\">"),
    ("<input{c}><input {c}/><input a=1 {c}{c}>", "", "<input checked><input  checked/><input a=1  checked checked>"),
    ("<input type='a'{d}><input{d}>", "", "<input type='a' aria-label=\"1\" class='a b' disabled><input aria-label=\"1\" class='a b' disabled>"),
    ("<script>if (a < b) 1</script><p>{x}</p>", "<", "<script>if (a < b) 1</script><p>&lt;</p>"),
    ("<script src=\"/a.js\"></script ><p>{x}</p>", "<", "<script src=\"/a.js\"></script ><p>&lt;</p>"),
];

pub const SPEC: &str = "fn main(terminal: Terminal)\n";

// Program z samymi błędami i linie z `return` po kolei.
pub fn wrong() -> (String, Vec<usize>) {
    let mut code = String::from("fn main(terminal: Terminal)\n  terminal.write(\"\")\n");
    let mut lines = vec![];
    for (i, (html, _)) in WRONG.iter().enumerate() {
        code += &format!("\nfn f{i}(x: String, y: String, h: Html) -> Html\n");
        lines.push(code.lines().count() + 1);
        code += &literal(html);
    }
    (code, lines)
}

// Program, który wypisuje każdą dobrą stronę w osobnej linii. d kończy się nową linią.
pub fn right() -> String {
    let mut code = String::new();
    let mut main = String::from("fn main(terminal: Terminal)\n  h = html\"<b title='1'>&amp;</b>\"\n  c = html\" checked\"\n  d = html\"\n    aria-label=\"1\" class='a b' disabled\n    \"\n");
    for (i, (html, x, _)) in RIGHT.iter().enumerate() {
        code += &format!("fn f{i}(x: String, h: Html, c: Html, d: Html) -> Html\n{}\n", literal(html));
        main += &format!("  terminal.write(to_string(f{i}(\"{}\", h, c, d)))\n", x.replace('"', "\\\""));
    }
    code + &main
}
