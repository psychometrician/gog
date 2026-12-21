-- Long inline code can break across lines in the PDF.
--
-- LaTeX breaks a word where it can put a hyphen, and it puts none in code. So a
-- long name with no space, such as `counties.to_crs(4326).to_file("…")`, ran
-- past the margin, and its end was cut off at the edge of the paper. A browser
-- wraps the same code by itself, so the web edition needs nothing here.
--
-- The code is split after `(`, `,`, `=`, `/`, and before `.`, and the split
-- points carry a penalty. LaTeX prefers any other break, so code that fits on
-- its line stays whole. No hyphen is drawn, because a reader would copy it.

if not FORMAT:match("latex") then
  return {}
end

local SHORTEST = 16
local BREAK = "\\penalty500\\relax{}"

local function pieces(s)
  local marked = s:gsub("([%(,=/])", "%1\0"):gsub("([%w%)%]])%.(%a)", "%1\0.%2")
  local out = {}
  for piece in marked:gmatch("[^%z]+") do out[#out + 1] = piece end
  return out
end

return {
  {
    traverse = "topdown",
    -- A heading is also a bookmark and a line of the contents, where LaTeX
    -- commands do not belong.
    Header = function(el) return el, false end,
    Code = function(el)
      if #el.text < SHORTEST then return nil end
      local parts = pieces(el.text)
      if #parts < 2 then return nil end
      local out = {}
      for i, piece in ipairs(parts) do
        if i > 1 then out[#out + 1] = pandoc.RawInline("latex", BREAK) end
        out[#out + 1] = pandoc.Code(piece, el.attr)
      end
      return out, false
    end,
  },
}
