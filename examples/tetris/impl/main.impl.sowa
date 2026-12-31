fn main(window: Window, random: Random)
  window.set_title("Tetris")
  var game = new_game(random.choice(shapes()), random.choice(shapes()))
  var pressed = []
  while window.is_open() && not contains(pressed, "escape")
    window.show(picture(game), picture_width())
    pressed = window.pressed()
    game = step(game, pressed, window.held(), random.choice(shapes()))
