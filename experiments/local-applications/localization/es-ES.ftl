reader-unread = { $count ->
    [one] Tienes { $count } publicación sin leer.
   *[other] Tienes { $count } publicaciones sin leer.
    }
reader-update = En { $feed } publicó { $author }.
reader-time = Actualizado el { DATETIME($at, dateStyle: "long", timeStyle: "short") } UTC.
reader-hint = Copiar la dirección de { $feed } al portapapeles.
host-cost = ¿Pagar { NUMBER($amount) } a { $provider }?
host-post = ¿Publicar en { $feed }? Cualquiera puede leer y guardar una copia. Cancela para mantener el borrador en privado.
