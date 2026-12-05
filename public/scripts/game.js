async function get_game_id() {
    let queries = window.location.search.split(/[?|&]/);
    let game_id = "";

    for (q of queries) {
        if (q.startsWith("game_id=") && q !== "game_id=") {
            game_id = q.split("=")[1];
        }
    }

    if (game_id === "") {
        let res = await api("/game/new_game", { method: "POST" });

        if (!res.ok) {
            throw new Error("failed to request new game");
        }

        game_id = await res.text();
    }

    return game_id;
}

async function main() {
    let game_id = await get_game_id();

    document.getElementById("game-id-span").innerText = game_id;
}

main()

