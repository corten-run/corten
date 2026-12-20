- Give an agent tool a view with `Tools::ui(Ui::new(..).shows(tool))`: the MCP endpoint serves it
  as an MCP Apps `ui://` resource and names it in the tool's `_meta.ui`, and hosts that do not
  render views still get the tool's result.
  [#3518 The MCP endpoint serves no ui:// resources and writes no _meta.ui on tools, so an MCP Apps host cannot find a tool's view](https://github.com/corten-run/corten/issues/3518)
