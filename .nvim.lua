local function cycle_files(step)
    local targets = {}
    local old_buffers = {}
    local diff_buf = nil

    for _, win in ipairs(vim.api.nvim_tabpage_list_wins(0)) do
        local buf = vim.api.nvim_win_get_buf(win)
        local path = vim.api.nvim_buf_get_name(buf)
        local dir = vim.fn.fnamemodify(path, ":h")
        local file = vim.fn.fnamemodify(path, ":t")

        if vim.bo[buf].buftype == "nofile"
          and vim.bo[buf].filetype == "diff" then
            diff_buf = buf
        else
            local prefix, num, ext =
                file:match("^(.-)(%d+)(%..+)$")

            if not num then
                print("Pattern did not matchi: " .. file)
                return
            end

            local next_file =
                dir .. "/" .. prefix ..
                (tonumber(num) + step) .. ext

            if vim.fn.filereadable(next_file) == 0 then
                print("File not found: " .. next_file)
                return
            end

            if vim.bo[buf].modified then
                print("Save your changes first")
                return
            end

            table.insert(targets, {
                win = win,
                file = next_file,
                col = vim.api.nvim_win_get_position(win)[2]
            })

            old_buffers[buf] = true
        end
    end

    if #targets ~= 3 or not diff_buf then
        print("Expected three file windows and TestDiff")
        return
    end

    -- Sort windows from left to right
    table.sort(targets, function(a, b)
        return a.col < b.col
    end)

    -- Open the next set of files
    for _, target in ipairs(targets) do
        vim.api.nvim_win_call(target.win, function()
            vim.cmd("edit " .. vim.fn.fnameescape(target.file))
        end)
    end

    -- Calculate the diff between the middle and right files
    local lines = vim.fn.systemlist({
        "diff", "-u", "--",
        targets[2].file,
        targets[3].file
    })

    -- Update the diff buffer
    vim.bo[diff_buf].modifiable = true
    vim.api.nvim_buf_set_lines(diff_buf, 0, -1, false, lines)
    vim.bo[diff_buf].modified = false
    vim.bo[diff_buf].modifiable = false

    -- Delete the previous file buffers
    for buf in pairs(old_buffers) do
        if vim.api.nvim_buf_is_valid(buf)
            and #vim.fn.win_findbuf(buf) == 0 then
            vim.api.nvim_buf_delete(buf, { force = false })
        end
    end
end

vim.keymap.set("n", "<A-Right>", function() cycle_files(1) end)
vim.keymap.set("n", "<A-Left>", function() cycle_files(-1) end)
