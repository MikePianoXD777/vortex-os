//! `vortex-mcp-rs`: el servidor MCP de Vortexine's OS. `bin/vortex-mcp` (el comando que registra Claude Code)
//! ejecuta este binario.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("navegador") {
        std::process::exit(vortex_mcp::cli::cli_navegador(&args[1..]));
    }
    vortex_mcp::mcp::servir();
}
