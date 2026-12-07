```text
How do people with projects in multiple drives like A:, D: manage and use uv? Like they might be using different drives for different projects. What are the best options for this situation?
```

The best way to handle uv across multiple drives is to keep a single cache on your largest data drive (`D:\`) and let uv copy files to `A:\`, or centralize all your .venv folders onto D:\ using UV_PROJECT_ENVIRONMENT.
Because Windows NTFS hardlinks physically cannot span across different drive letters (`A:\` and `D:\`), developers with multi-drive setups generally choose one of four practical patterns depending on their disk sizes and workflow:

Strategy	How It Works	Best When...	Trade-Offs
1. One Cache on Largest Drive (Recommended)	Set UV_CACHE_DIR="D:\uv-cache". Projects on `D:\` get instant zero-space hardlinks; projects on `A:\` fall back to copying from `D:\`.	`D:\` has plenty of space and `A:\` only holds a few active projects.	`A:\` projects take real disk space and sync slightly slower, though downloads are still cached.
2. Per-Drive Cache via Profile/Direnv	Automatically set UV_CACHE_DIR to <CurrentDrive>:\uv-cache in your PowerShell profile or via direnv / .env files.	Both `A:\` and `D:\` are huge drives with dozens of heavy projects (e.g., PyTorch/CUDA).	You end up maintaining two separate caches, duplicating downloaded wheels across drives.
3. Centralize All .venvs on `D:\`	Set UV_CACHE_DIR="D:\uv-cache" and point UV_PROJECT_ENVIRONMENT to a dedicated folder on `D:\` (e.g., D:\venvs\my-proj).	`A:\` is a small/fast drive where you only want source code, while `D:\` is bulk storage.	.venv no longer lives inside your project folder; some IDEs need manual interpreter selection.
4. Symbolic Links (--link-mode=symlink)	Configure UV_LINK_MODE=symlink so uv creates cross-drive symlinks from A:\...\.venv to D:\uv-cache.	You strictly want zero extra disk usage across drives and understand symlink quirks.	Requires Windows Developer Mode or Admin rights; breaks if you move/clean the cache; some tools dislike symlinks.


How to Set Up the Top Options


Option 1: Single Cache on Your Main Drive (Simplest)

If `D:\` is your main workspace drive and `A:\` only has occasional projects, put the cache on `D:\` and don't overcomplicate it:
```powershell
setx UV_CACHE_DIR "D:\uv-cache"
```
• On `D:\`: uv creates hardlinks (instant, 0 extra bytes).
• On `A:\`: uv skips re-downloading packages and copies them directly from `D:\`uv-cache (still very fast on SSDs).

Option 2: Automatic Per-Drive Cache in PowerShell

If both `A:\` and `D:\` hold massive environments and you want native hardlinking on both drives, add a small function to your PowerShell $PROFILE (notepad $PROFILE) that switches UV_CACHE_DIR whenever you run uv based on your current drive letter:
```powershell
function uv {
    $drive = (Get-Location).Drive.Name
    if ($drive -in @('A', 'D')) {
        $env:UV_CACHE_DIR = "${drive}:\uv-cache"
    }
    & uv.exe @args
}
```
(Note: IDEs like VS Code that invoke uv.exe directly won't run your PowerShell wrapper unless you also set UV_CACHE_DIR in a project .env file or workspace settings.)

Option 3: Keep Code on `A:\`, Put All .venv Folders on `D:\`

If `A:\` is a smaller drive (like a fast NVMe or RAM disk) and `D:\` is a large storage drive, keep both the cache and all virtual environments on `D:\` so hardlinks always work:
1. Set a global cache on `D:\`:
```powershell
setx UV_CACHE_DIR "D:\uv-cache"
```
2. In your A:\my-project folder, add a .env file (and tell uv to load it with uv run --env-file .env, or set the variable in your IDE/shell):
```env
UV_PROJECT_ENVIRONMENT=D:\venvs\my-project
```
If you share:
• The drive sizes and types (e.g., SSD vs. HDD, or if A: is a temporary/RAM drive)
• Whether you mainly run uv from PowerShell or an IDE (like VS Code or PyCharm)
I can recommend the cleanest setup for your exact workflow.